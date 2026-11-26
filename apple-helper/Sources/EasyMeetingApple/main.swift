// Easy Meeting Apple helper: dictation, translation and system TTS for the Rust app.
// Protocol: one JSON object per line on stdin (commands) and stdout (events).
// Exits when stdin closes (the app quit or crashed).

import AVFoundation
import Foundation
import HelperCore
import Speech
import Translation

// MARK: - Output

actor Output {
    func send(_ e: Event) {
        FileHandle.standardOutput.write(Data((e.jsonLine() + "\n").utf8))
    }
}
let out = Output()

// MARK: - Speech recognition

actor Dictation {
    private let who: SpeechStream
    init(stream: SpeechStream) { self.who = stream }
    private var transcriber: DictationTranscriber?
    private var analyzer: SpeechAnalyzer?
    private var input: AsyncStream<AnalyzerInput>.Continuation?
    private var results: Task<Void, Never>?
    private var converter: AVAudioConverter?
    private var analyzerFormat: AVAudioFormat?
    private let sourceFormat = AVAudioFormat(commonFormat: .pcmFormatInt16, sampleRate: 16000, channels: 1, interleaved: true)!
    private var detector = SilenceDetector(sampleRate: 16000, config: .sentence)
    private var fed: Int64 = 0
    private var config: SegmentConfig = .sentence

    func start(locale: String, config: SegmentConfig) async throws {
        await stop()
        let t = DictationTranscriber(locale: Locale(identifier: locale), contentHints: [],
                                     transcriptionOptions: [.punctuation], reportingOptions: [.volatileResults],
                                     attributeOptions: [])
        if let req = try await AssetInventory.assetInstallationRequest(supporting: [t]) {
            // Report download progress so the app can show it (UI spec §7.2).
            let who = self.who
            let progress = req.progress
            let reporter = Task {
                var last = -1
                while !Task.isCancelled {
                    let pct = Int((progress.fractionCompleted * 100).rounded())
                    if pct != last {
                        last = pct
                        await out.send(.speechDownload(stream: who, locale: locale, percent: pct))
                    }
                    try? await Task.sleep(for: .milliseconds(500))
                }
            }
            defer { reporter.cancel() }
            try await req.downloadAndInstall()
        }
        let a = SpeechAnalyzer(modules: [t])
        guard let fmt = await SpeechAnalyzer.bestAvailableAudioFormat(compatibleWith: [t]) else {
            throw NSError(domain: "helper", code: 1, userInfo: [NSLocalizedDescriptionKey: "no audio format for \(locale)"])
        }
        analyzerFormat = fmt
        converter = fmt == sourceFormat ? nil : AVAudioConverter(from: sourceFormat, to: fmt)
        let (stream, cont) = AsyncStream<AnalyzerInput>.makeStream()
        try await a.start(inputSequence: stream)
        transcriber = t; analyzer = a; input = cont
        fed = 0
        detector = SilenceDetector(sampleRate: 16000, config: config)
        self.config = config
        results = Task {
            do {
                for try await r in t.results {
                    let text = String(r.text.characters).trimmingCharacters(in: .whitespacesAndNewlines)
                    guard !text.isEmpty else { continue }
                    await out.send(r.isFinal ? .final(stream: who, text: text) : .partial(stream: who, text: text))
                }
            } catch {
                await out.send(.error(id: nil, message: "dictation: \(error.localizedDescription)"))
            }
        }
    }

    func feed(_ samples: [Int16]) async {
        guard let input, let analyzer, !samples.isEmpty else { return }
        let n = AVAudioFrameCount(samples.count)
        guard let buf = AVAudioPCMBuffer(pcmFormat: sourceFormat, frameCapacity: n) else { return }
        buf.frameLength = n
        samples.withUnsafeBufferPointer { src in
            buf.int16ChannelData![0].update(from: src.baseAddress!, count: samples.count)
        }
        var toSend = buf
        if let converter, let fmt = analyzerFormat {
            let cap = AVAudioFrameCount(Double(n) * fmt.sampleRate / 16000) + 32
            guard let converted = AVAudioPCMBuffer(pcmFormat: fmt, frameCapacity: cap) else { return }
            var given = false
            _ = converter.convert(to: converted, error: nil) { _, status in
                if given { status.pointee = .noDataNow; return nil }
                given = true; status.pointee = .haveData; return buf
            }
            toSend = converted
        }
        input.yield(AnalyzerInput(buffer: toSend, bufferStartTime: CMTime(value: fed, timescale: 16000)))
        fed += Int64(samples.count)
        if let cutAt = detector.feed(samples) {
            // Apple dictation does not finalize on pauses; force it at the word boundary.
            // Never await it here: finalizing mid-speech needs audio *after* the cut point,
            // and awaiting would stop us feeding that audio (deadlock).
            let through = CMTime(value: max(cutAt, 1), timescale: 16000)
            Task { try? await analyzer.finalize(through: through) }
        }
    }

    /// Finalize all audio fed so far, e.g. when push-to-talk is released.
    func flush() async {
        guard let analyzer, fed > 0 else { return }
        let through = CMTime(value: fed, timescale: 16000)
        // Finalizing needs audio well past the cut point (measured: 1 s is not enough,
        // 2 s finalizes in ~50 ms; it is processed instantly, not in real time).
        // Never await the finalize, so the command loop never blocks.
        await feed([Int16](repeating: 0, count: 16000 * 2))
        detector = SilenceDetector(sampleRate: 16000, config: config)
        Task { try? await analyzer.finalize(through: through) }
    }

    func stop() async {
        input?.finish()
        try? await analyzer?.finalizeAndFinishThroughEndOfInput()
        _ = await results?.value
        input = nil; analyzer = nil; transcriber = nil; results = nil
    }
}

// MARK: - Translation

@MainActor
final class Translator {
    private var sessions: [String: TranslationSession] = [:]

    func translate(_ text: String, from source: String, to target: String) async throws -> String {
        let key = "\(source)>\(target)"
        let session = sessions[key] ?? TranslationSession(
            installedSource: Locale.Language(identifier: source), target: Locale.Language(identifier: target))
        sessions[key] = session
        return try await session.translate(text).targetText
    }
}

// MARK: - System voice

final class Speaker: @unchecked Sendable {
    private let synth = AVSpeechSynthesizer()
    private let lock = NSLock()
    private var epoch = 0

    static func voiceLocale(_ lang: String) -> String {
        ["ja": "ja-JP", "en": "en-US", "id": "id-ID"][lang] ?? lang
    }

    func speak(id: Int, text: String, lang: String) {
        lock.lock(); let myEpoch = epoch; lock.unlock()
        let u = AVSpeechUtterance(string: text)
        u.voice = AVSpeechSynthesisVoice(language: Self.voiceLocale(lang))
        var finished = false
        synth.write(u) { [weak self] buffer in
            guard let self, let pcm = buffer as? AVAudioPCMBuffer else { return }
            self.lock.lock(); let current = self.epoch == myEpoch; self.lock.unlock()
            if pcm.frameLength == 0 || !current {
                if !finished { finished = true; Task { await out.send(.speechDone(id: id)) } }
                return
            }
            let rate = Int(pcm.format.sampleRate)
            let samples: [Int16]
            if let f = pcm.floatChannelData {
                samples = pcm16(fromFloat: Array(UnsafeBufferPointer(start: f[0], count: Int(pcm.frameLength))))
            } else if let i = pcm.int16ChannelData {
                samples = Array(UnsafeBufferPointer(start: i[0], count: Int(pcm.frameLength)))
            } else { return }
            Task { await out.send(.speechAudio(id: id, samples: samples, rate: rate)) }
        }
    }

    func cancel() {
        lock.lock(); epoch += 1; lock.unlock()
        synth.stopSpeaking(at: .immediate)
    }
}

// MARK: - Main loop

let dictationMe = Dictation(stream: .me)
let dictationThem = Dictation(stream: .them)
func dictation(_ s: SpeechStream) -> Dictation { s == .me ? dictationMe : dictationThem }
@MainActor let translator = Translator()
let speaker = Speaker()
let tap = AudioTap()
let tapControl = DispatchQueue(label: "easymeeting.tap.control")

/// Tap audio arrives on a Core Audio queue; this keeps it in order into the actor.
let (tapAudio, tapAudioIn) = AsyncStream<[Int16]>.makeStream(bufferingPolicy: .bufferingNewest(200))

@main
struct Main {
    static func main() async {
        await out.send(.ready)
        Task {
            for await samples in tapAudio { await dictationThem.feed(samples) }
        }
        do {
            for try await line in FileHandle.standardInput.bytes.lines {
                let cmd: Command
                do { cmd = try JSONDecoder().decode(Command.self, from: Data(line.utf8)) } catch {
                    await out.send(.error(id: nil, message: "bad command: \(error.localizedDescription)"))
                    continue
                }
                switch cmd {
                case .startSpeech(let stream, let locale, let config):
                    // Starting can download a dictation model for minutes; the other stream and
                    // translations must keep working meanwhile. Audio sent before it is ready is dropped.
                    Task {
                        do {
                            try await dictation(stream).start(locale: locale, config: config)
                            await out.send(.speechReady(stream: stream, locale: locale))
                        } catch {
                            await out.send(.error(id: nil, message: "dictation \(stream.rawValue) \(locale): \(error.localizedDescription)"))
                        }
                    }
                case .audio(let stream, let samples):
                    await dictation(stream).feed(samples)
                case .stopSpeech(let stream):
                    await dictation(stream).stop()
                case .flushSpeech(let stream):
                    await dictation(stream).flush()
                case .startTap(let bundleIds, let pids):
                    // Creating a tap can wait on the System Audio Recording permission prompt;
                    // never block the command loop (the user's own dictation must keep flowing).
                    // Core Audio control calls stay on one plain dispatch queue, outside Swift tasks.
                    tapControl.async {
                        do {
                            let apps = try tap.start(bundleIds: bundleIds, pids: pids) { tapAudioIn.yield($0) }
                            Task { await out.send(.tapStarted(apps: apps)) }
                        } catch {
                            let message = error.localizedDescription
                            Task { await out.send(.tapFailed(message: message)) }
                        }
                    }
                case .stopTap:
                    tapControl.async {
                        tap.stop()
                        Task { await out.send(.tapStopped) }
                    }
                case .listAudioApps:
                    await out.send(.audioApps(listAudioProcesses().map(\.app)))
                case .translate(let id, let text, let source, let target):
                    Task {
                        do { await out.send(.translation(id: id, text: try await translator.translate(text, from: source, to: target))) } catch {
                            await out.send(.error(id: id, message: "translate: \(String(describing: error))"))
                        }
                    }
                case .speak(let id, let text, let lang):
                    speaker.speak(id: id, text: text, lang: lang)
                case .cancelSpeak:
                    speaker.cancel()
                }
            }
        } catch {
            await out.send(.error(id: nil, message: "stdin: \(error.localizedDescription)"))
        }
        tapControl.sync { tap.stop() }
        await dictationMe.stop()
        await dictationThem.stop()
        exit(0)
    }
}

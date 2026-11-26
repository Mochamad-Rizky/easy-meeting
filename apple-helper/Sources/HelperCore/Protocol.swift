import Foundation

/// Version of this JSON-line protocol, sent in `ready` and checked by the app.
public let protocolVersion = 2

/// Whose speech a dictation stream carries: the user's mic, or the meeting app (process tap).
public enum SpeechStream: String, Equatable, Sendable, Codable {
    case me, them
}

/// One JSON line from the app (stdin).
public enum Command: Equatable, Sendable {
    case startSpeech(stream: SpeechStream, locale: String, config: SegmentConfig)
    case audio(stream: SpeechStream, samples: [Int16])
    case stopSpeech(stream: SpeechStream)
    /// Finalize everything heard so far right now (push-to-talk released), without stopping.
    case flushSpeech(stream: SpeechStream)
    case translate(id: Int, text: String, source: String, target: String)
    case speak(id: Int, text: String, lang: String)
    case cancelSpeak
    /// Capture the audio these apps play (prefix match on bundle id, or exact pids) into the `them` stream.
    case startTap(bundleIds: [String], pids: [Int32])
    case stopTap
    case listAudioApps
}

/// A process that plays audio, as seen by Core Audio.
public struct AudioApp: Equatable, Sendable {
    public let pid: Int32
    public let bundleId: String
    public let playing: Bool
    public init(pid: Int32, bundleId: String, playing: Bool) {
        self.pid = pid; self.bundleId = bundleId; self.playing = playing
    }
}

extension Command: Decodable {
    private enum Keys: String, CodingKey {
        case cmd, stream, locale, pcm, id, text, source, target, lang
        case bundleIds = "bundle_ids", pids
        case silenceMs = "silence_ms", softAfterMs = "soft_after_ms", softSilenceMs = "soft_silence_ms"
        case maxSegmentMs = "max_segment_ms"
    }

    public init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: Keys.self)
        let stream = try c.decodeIfPresent(SpeechStream.self, forKey: .stream) ?? .me
        switch try c.decode(String.self, forKey: .cmd) {
        case "start_speech":
            let d = SegmentConfig.sentence
            self = .startSpeech(
                stream: stream,
                locale: try c.decode(String.self, forKey: .locale),
                config: SegmentConfig(
                    silenceMs: try c.decodeIfPresent(Int.self, forKey: .silenceMs) ?? d.silenceMs,
                    softAfterMs: try c.decodeIfPresent(Int.self, forKey: .softAfterMs) ?? d.softAfterMs,
                    softSilenceMs: try c.decodeIfPresent(Int.self, forKey: .softSilenceMs) ?? d.softSilenceMs,
                    maxSegmentMs: try c.decodeIfPresent(Int.self, forKey: .maxSegmentMs) ?? d.maxSegmentMs))
        case "audio": self = .audio(stream: stream, samples: try decodePCM16(base64: c.decode(String.self, forKey: .pcm)))
        case "stop_speech": self = .stopSpeech(stream: stream)
        case "flush_speech": self = .flushSpeech(stream: stream)
        case "start_tap":
            self = .startTap(bundleIds: try c.decodeIfPresent([String].self, forKey: .bundleIds) ?? [],
                             pids: try c.decodeIfPresent([Int32].self, forKey: .pids) ?? [])
        case "stop_tap": self = .stopTap
        case "list_audio_apps": self = .listAudioApps
        case "translate":
            self = .translate(id: try c.decode(Int.self, forKey: .id), text: try c.decode(String.self, forKey: .text),
                              source: try c.decode(String.self, forKey: .source), target: try c.decode(String.self, forKey: .target))
        case "speak":
            self = .speak(id: try c.decode(Int.self, forKey: .id), text: try c.decode(String.self, forKey: .text),
                          lang: try c.decode(String.self, forKey: .lang))
        case "cancel_speak": self = .cancelSpeak
        case let other:
            throw DecodingError.dataCorruptedError(forKey: .cmd, in: c, debugDescription: "unknown cmd \(other)")
        }
    }
}

/// One JSON line to the app (stdout).
public enum Event: Equatable, Sendable {
    case ready
    /// Dictation for this stream is running (its model may have been downloaded first).
    case speechReady(stream: SpeechStream, locale: String)
    /// A dictation model is being downloaded for this stream.
    case speechDownload(stream: SpeechStream, locale: String, percent: Int)
    case partial(stream: SpeechStream, text: String)
    case final(stream: SpeechStream, text: String)
    /// The tap captures these processes (bundle ids).
    case tapStarted(apps: [String])
    case tapStopped
    /// No matching process, or Core Audio refused (for example, no System Audio Recording permission).
    case tapFailed(message: String)
    case audioApps([AudioApp])
    case translation(id: Int, text: String)
    case speechAudio(id: Int, samples: [Int16], rate: Int)
    case speechDone(id: Int)
    case error(id: Int?, message: String)

    /// Compact single-line JSON (JSONSerialization escapes newlines in strings).
    public func jsonLine() -> String {
        var o: [(String, Any)]
        switch self {
        case .ready: o = [("event", "ready"), ("protocol", protocolVersion)]
        case .speechReady(let s, let l): o = [("event", "speech_ready"), ("stream", s.rawValue), ("locale", l)]
        case .speechDownload(let s, let l, let p): o = [("event", "speech_download"), ("stream", s.rawValue), ("locale", l), ("percent", p)]
        case .partial(let s, let t): o = [("event", "partial"), ("stream", s.rawValue), ("text", t)]
        case .final(let s, let t): o = [("event", "final"), ("stream", s.rawValue), ("text", t)]
        case .tapStarted(let apps): o = [("event", "tap_started"), ("apps", apps)]
        case .tapStopped: o = [("event", "tap_stopped")]
        case .tapFailed(let m): o = [("event", "tap_failed"), ("message", m)]
        case .audioApps(let apps):
            o = [("event", "audio_apps"), ("apps", apps.map { ["pid": Int($0.pid), "bundle_id": $0.bundleId, "playing": $0.playing] as [String: Any] })]
        case .translation(let id, let t): o = [("event", "translation"), ("id", id), ("text", t)]
        case .speechAudio(let id, let s, let r): o = [("event", "speech_audio"), ("id", id), ("pcm", encodePCM16(s)), ("rate", r)]
        case .speechDone(let id): o = [("event", "speech_done"), ("id", id)]
        case .error(let id, let m): o = [("event", "error")] + (id.map { [("id", $0 as Any)] } ?? []) + [("message", m)]
        }
        // Keep key order stable for readability and tests.
        let parts = o.map { key, value -> String in
            let v: Data = (try? JSONSerialization.data(withJSONObject: value, options: [.fragmentsAllowed, .withoutEscapingSlashes, .sortedKeys])) ?? Data("null".utf8)
            return "\"\(key)\":\(String(decoding: v, as: UTF8.self))"
        }
        return "{" + parts.joined(separator: ",") + "}"
    }
}

public func encodePCM16(_ samples: [Int16]) -> String {
    samples.withUnsafeBufferPointer { Data(buffer: $0) }.base64EncodedString()
}

public func decodePCM16(base64: String) throws -> [Int16] {
    guard let d = Data(base64Encoded: base64), d.count % 2 == 0 else {
        throw DecodingError.dataCorrupted(.init(codingPath: [], debugDescription: "bad pcm"))
    }
    return d.withUnsafeBytes { Array($0.bindMemory(to: Int16.self)) }
}

public func pcm16(fromFloat samples: [Float]) -> [Int16] {
    samples.map { Int16((max(-1, min(1, $0)) * 32767).rounded()) }
}

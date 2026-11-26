import Foundation
import Testing
@testable import HelperCore

@Test func decodesCommands() throws {
    let d = { (s: String) in try JSONDecoder().decode(Command.self, from: Data(s.utf8)) }
    #expect(try d(#"{"cmd":"start_speech","locale":"id-ID"}"#) == .startSpeech(stream: .me, locale: "id-ID", config: .sentence))
    #expect(try d(#"{"cmd":"start_speech","locale":"id-ID","silence_ms":180,"soft_after_ms":4000,"soft_silence_ms":120,"max_segment_ms":10000}"#)
        == .startSpeech(stream: .me, locale: "id-ID", config: .phrase))
    #expect(try d(#"{"cmd":"start_speech","stream":"them","locale":"ja-JP"}"#) == .startSpeech(stream: .them, locale: "ja-JP", config: .sentence))
    #expect(try d(#"{"cmd":"stop_speech"}"#) == .stopSpeech(stream: .me))
    #expect(try d(#"{"cmd":"stop_speech","stream":"them"}"#) == .stopSpeech(stream: .them))
    #expect(try d(#"{"cmd":"start_tap","bundle_ids":["us.zoom.xos"]}"#) == .startTap(bundleIds: ["us.zoom.xos"], pids: []))
    #expect(try d(#"{"cmd":"start_tap","pids":[42]}"#) == .startTap(bundleIds: [], pids: [42]))
    #expect(try d(#"{"cmd":"stop_tap"}"#) == .stopTap)
    #expect(try d(#"{"cmd":"flush_speech"}"#) == .flushSpeech(stream: .me))
    #expect(try d(#"{"cmd":"list_audio_apps"}"#) == .listAudioApps)
    #expect(try d(#"{"cmd":"translate","id":7,"text":"halo","source":"id","target":"ja"}"#)
        == .translate(id: 7, text: "halo", source: "id", target: "ja"))
    #expect(try d(#"{"cmd":"speak","id":3,"text":"はい","lang":"ja"}"#) == .speak(id: 3, text: "はい", lang: "ja"))
    #expect(try d(#"{"cmd":"cancel_speak"}"#) == .cancelSpeak)
    #expect(try d(#"{"cmd":"audio","pcm":"AQD+/w=="}"#) == .audio(stream: .me, samples: [1, -2]))
    #expect(throws: (any Error).self) { try d(#"{"cmd":"nope"}"#) }
}

@Test func encodesEventsAsOneLine() throws {
    #expect(Event.ready.jsonLine() == #"{"event":"ready","protocol":2}"#)
    #expect(Event.speechReady(stream: .them, locale: "ja-JP").jsonLine() == #"{"event":"speech_ready","stream":"them","locale":"ja-JP"}"#)
    #expect(Event.speechDownload(stream: .them, locale: "ja-JP", percent: 40).jsonLine()
        == #"{"event":"speech_download","stream":"them","locale":"ja-JP","percent":40}"#)
    #expect(Event.final(stream: .me, text: "Baik").jsonLine() == #"{"event":"final","stream":"me","text":"Baik"}"#)
    #expect(Event.partial(stream: .them, text: "はい").jsonLine() == #"{"event":"partial","stream":"them","text":"はい"}"#)
    #expect(Event.tapStarted(apps: ["us.zoom.xos"]).jsonLine() == #"{"event":"tap_started","apps":["us.zoom.xos"]}"#)
    #expect(Event.audioApps([AudioApp(pid: 7, bundleId: "us.zoom.xos", playing: true)]).jsonLine()
        == #"{"event":"audio_apps","apps":[{"bundle_id":"us.zoom.xos","pid":7,"playing":true}]}"#)
    #expect(Event.translation(id: 7, text: "はい").jsonLine() == #"{"event":"translation","id":7,"text":"はい"}"#)
    #expect(Event.speechAudio(id: 3, samples: [1, -2], rate: 22050).jsonLine()
        == #"{"event":"speech_audio","id":3,"pcm":"AQD+/w==","rate":22050}"#)
    #expect(Event.error(id: nil, message: "x\ny").jsonLine() == #"{"event":"error","message":"x\ny"}"#)
    #expect(!Event.partial(stream: .me, text: "a\nb").jsonLine().contains("\n"))
}

@Test func floatToPCM16Clips() {
    #expect(pcm16(fromFloat: [0, 2, -2, 0.5]) == [0, 32767, -32767, 16384])
}

// 10 ms building blocks at 16 kHz
let loud10 = [Int16](repeating: 3000, count: 160)
let quiet10 = [Int16](repeating: 10, count: 160)
func ms(_ block: [Int16], _ n: Int) -> [Int16] { Array([[Int16]](repeating: block, count: n / 10).joined()) }

let phrase = SegmentConfig.phrase

@Test func cutsAtPhrasePauseThroughEndOfVoice() {
    var d = SilenceDetector(sampleRate: 16000, config: phrase)
    #expect(d.feed(ms(quiet10, 500)) == nil, "silence before speech never cuts")
    #expect(d.feed(ms(loud10, 1000)) == nil)                 // voice ends at 1.5 s
    #expect(d.feed(ms(quiet10, 170)) == nil)
    #expect(d.feed(ms(quiet10, 10)) == 24000, "cut through end of voice (1.5 s)")
    #expect(d.feed(ms(quiet10, 300)) == nil, "fires once per pause")
}

@Test func briefWordGapDoesNotCutEarly() {
    var d = SilenceDetector(sampleRate: 16000, config: phrase)
    #expect(d.feed(ms(loud10, 1000)) == nil)
    #expect(d.feed(ms(quiet10, 60)) == nil, "60 ms word gap before 3 s is not a cut")
    #expect(d.feed(ms(loud10, 500)) == nil)
}

@Test func phraseConfigMatchesMeasuredSpeech() {
    // Measured on fluent Indonesian: commas ≈ 200–230 ms; gaps inside words
    // (quiet fricatives like "s") reach 50–70 ms, so short cuts need ≥ 120 ms.
    #expect(SegmentConfig.phrase == SegmentConfig(silenceMs: 180, softAfterMs: 4000, softSilenceMs: 120, maxSegmentMs: 10000))
}

@Test func fricativeLengthGapNeverCuts() {
    var d = SilenceDetector(sampleRate: 16000, config: phrase)
    #expect(d.feed(ms(loud10, 5000)) == nil)
    #expect(d.feed(ms(quiet10, 70)) == nil, "70 ms (like an 's') must not split a word")
    #expect(d.feed(ms(loud10, 100)) == nil)
}

@Test func afterSoftLimitAShortPauseCuts() {
    var d = SilenceDetector(sampleRate: 16000, config: phrase)
    #expect(d.feed(ms(loud10, 4000)) == nil)                 // voice ends at 4.0 s
    #expect(d.feed(ms(quiet10, 110)) == nil)
    #expect(d.feed(ms(quiet10, 10)) == 64000, "120 ms pause after 4 s of speech cuts at the end of voice")
}

@Test func hardCutOnlyAsLastResort() {
    var d = SilenceDetector(sampleRate: 16000, config: phrase)
    var cut: Int64? = nil
    for _ in 0..<99 { if let c = d.feed(ms(loud10, 100)) { cut = c } }
    #expect(cut == nil)
    cut = d.feed(ms(loud10, 100))                             // 10.0 s non-stop
    #expect(cut == 160000)
}

@Test func cutPositionsAreAbsoluteAcrossSegments() {
    var d = SilenceDetector(sampleRate: 16000, config: phrase)
    _ = d.feed(ms(loud10, 1000)); #expect(d.feed(ms(quiet10, 200)) == 16000)
    _ = d.feed(ms(loud10, 1000)); #expect(d.feed(ms(quiet10, 200)) == 35200)
}

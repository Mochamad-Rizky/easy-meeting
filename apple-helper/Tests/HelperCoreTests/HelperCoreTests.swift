import Foundation
import Testing
@testable import HelperCore

@Test func decodesCommands() throws {
    let d = { (s: String) in try JSONDecoder().decode(Command.self, from: Data(s.utf8)) }
    #expect(try d(#"{"cmd":"start_speech","locale":"id-ID"}"#) == .startSpeech(locale: "id-ID"))
    #expect(try d(#"{"cmd":"stop_speech"}"#) == .stopSpeech)
    #expect(try d(#"{"cmd":"translate","id":7,"text":"halo","source":"id","target":"ja"}"#)
        == .translate(id: 7, text: "halo", source: "id", target: "ja"))
    #expect(try d(#"{"cmd":"speak","id":3,"text":"はい","lang":"ja"}"#) == .speak(id: 3, text: "はい", lang: "ja"))
    #expect(try d(#"{"cmd":"cancel_speak"}"#) == .cancelSpeak)
    #expect(try d(#"{"cmd":"audio","pcm":"AQD+/w=="}"#) == .audio(samples: [1, -2]))
    #expect(throws: (any Error).self) { try d(#"{"cmd":"nope"}"#) }
}

@Test func encodesEventsAsOneLine() throws {
    #expect(Event.final(text: "Baik").jsonLine() == #"{"event":"final","text":"Baik"}"#)
    #expect(Event.translation(id: 7, text: "はい").jsonLine() == #"{"event":"translation","id":7,"text":"はい"}"#)
    #expect(Event.speechAudio(id: 3, samples: [1, -2], rate: 22050).jsonLine()
        == #"{"event":"speech_audio","id":3,"pcm":"AQD+/w==","rate":22050}"#)
    #expect(Event.error(id: nil, message: "x\ny").jsonLine() == #"{"event":"error","message":"x\ny"}"#)
    #expect(!Event.partial(text: "a\nb").jsonLine().contains("\n"))
}

@Test func floatToPCM16Clips() {
    #expect(pcm16(fromFloat: [0, 2, -2, 0.5]) == [0, 32767, -32767, 16384])
}

@Test func silenceDetectorFiresOnceAfterSpeechThenSilence() {
    var d = SilenceDetector(sampleRate: 16000, silenceMs: 600, maxSegmentMs: 12000)
    let voice = [Int16](repeating: 3000, count: 1600)   // 100 ms loud
    let quiet = [Int16](repeating: 10, count: 1600)     // 100 ms silence
    #expect(d.feed(quiet) == false, "silence before any speech never fires")
    #expect(d.feed(voice) == false)
    for _ in 0..<5 { #expect(d.feed(quiet) == false) } // 500 ms
    #expect(d.feed(quiet) == true)                      // 600 ms → finalize
    #expect(d.feed(quiet) == false, "fires once per utterance")
}

@Test func silenceDetectorCapsLongSegments() {
    var d = SilenceDetector(sampleRate: 16000, silenceMs: 600, maxSegmentMs: 1000)
    let voice = [Int16](repeating: 3000, count: 1600)
    var fired = 0
    for _ in 0..<25 { if d.feed(voice) { fired += 1 } }   // 2.5 s non-stop speech
    #expect(fired == 2)
}

import Foundation

/// One JSON line from the app (stdin).
public enum Command: Equatable, Sendable {
    case startSpeech(locale: String, config: SegmentConfig)
    case audio(samples: [Int16])
    case stopSpeech
    case translate(id: Int, text: String, source: String, target: String)
    case speak(id: Int, text: String, lang: String)
    case cancelSpeak
}

extension Command: Decodable {
    private enum Keys: String, CodingKey {
        case cmd, locale, pcm, id, text, source, target, lang
        case silenceMs = "silence_ms", softAfterMs = "soft_after_ms", softSilenceMs = "soft_silence_ms"
        case maxSegmentMs = "max_segment_ms"
    }

    public init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: Keys.self)
        switch try c.decode(String.self, forKey: .cmd) {
        case "start_speech":
            let d = SegmentConfig.sentence
            self = .startSpeech(
                locale: try c.decode(String.self, forKey: .locale),
                config: SegmentConfig(
                    silenceMs: try c.decodeIfPresent(Int.self, forKey: .silenceMs) ?? d.silenceMs,
                    softAfterMs: try c.decodeIfPresent(Int.self, forKey: .softAfterMs) ?? d.softAfterMs,
                    softSilenceMs: try c.decodeIfPresent(Int.self, forKey: .softSilenceMs) ?? d.softSilenceMs,
                    maxSegmentMs: try c.decodeIfPresent(Int.self, forKey: .maxSegmentMs) ?? d.maxSegmentMs))
        case "audio": self = .audio(samples: try decodePCM16(base64: c.decode(String.self, forKey: .pcm)))
        case "stop_speech": self = .stopSpeech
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
    case partial(text: String)
    case final(text: String)
    case translation(id: Int, text: String)
    case speechAudio(id: Int, samples: [Int16], rate: Int)
    case speechDone(id: Int)
    case error(id: Int?, message: String)

    /// Compact single-line JSON (JSONSerialization escapes newlines in strings).
    public func jsonLine() -> String {
        var o: [(String, Any)]
        switch self {
        case .ready: o = [("event", "ready")]
        case .partial(let t): o = [("event", "partial"), ("text", t)]
        case .final(let t): o = [("event", "final"), ("text", t)]
        case .translation(let id, let t): o = [("event", "translation"), ("id", id), ("text", t)]
        case .speechAudio(let id, let s, let r): o = [("event", "speech_audio"), ("id", id), ("pcm", encodePCM16(s)), ("rate", r)]
        case .speechDone(let id): o = [("event", "speech_done"), ("id", id)]
        case .error(let id, let m): o = [("event", "error")] + (id.map { [("id", $0 as Any)] } ?? []) + [("message", m)]
        }
        // Keep key order stable for readability and tests.
        let parts = o.map { key, value -> String in
            let v: Data = (try? JSONSerialization.data(withJSONObject: value, options: [.fragmentsAllowed, .withoutEscapingSlashes])) ?? Data("null".utf8)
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

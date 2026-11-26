/// When to end an utterance. Apple dictation does not finalize on pauses by itself.
public struct SegmentConfig: Equatable, Sendable {
    /// A pause this long always ends the utterance.
    public var silenceMs: Int
    /// After this much speech without such a pause…
    public var softAfterMs: Int
    /// …a shorter gap (between words) is enough to cut.
    public var softSilenceMs: Int
    /// Hard cut for non-stop speech (last resort; may split a word).
    public var maxSegmentMs: Int

    public init(silenceMs: Int, softAfterMs: Int, softSilenceMs: Int, maxSegmentMs: Int) {
        self.silenceMs = silenceMs
        self.softAfterMs = softAfterMs
        self.softSilenceMs = softSilenceMs
        self.maxSegmentMs = maxSegmentMs
    }

    /// Whole sentences: wait for a clear pause.
    public static let sentence = SegmentConfig(silenceMs: 600, softAfterMs: 10_000, softSilenceMs: 180, maxSegmentMs: 15_000)
    /// Live phrases: comma-length pauses (≈200 ms measured); after 4 s a 120 ms pause
    /// (longer than quiet fricatives, 50–70 ms) also cuts.
    public static let phrase = SegmentConfig(silenceMs: 180, softAfterMs: 4_000, softSilenceMs: 120, maxSegmentMs: 10_000)
}

/// Finds utterance boundaries in 10 ms frames and reports where to finalize
/// (absolute sample index of the end of the last voiced frame).
public struct SilenceDetector: Sendable {
    /// RMS above this (≈ 0.01 full scale) counts as voice.
    public static let voiceRMS: Double = 328

    let frame: Int
    let silence: Int, softAfter: Int, softSilence: Int, maxSegment: Int
    var pending: [Int16] = []
    var pos: Int64 = 0
    var inSpeech = false
    var quietRun = 0
    var segment = 0
    var lastVoiceEnd: Int64 = 0

    public init(sampleRate: Int, config: SegmentConfig) {
        frame = sampleRate / 100
        silence = sampleRate * config.silenceMs / 1000
        softAfter = sampleRate * config.softAfterMs / 1000
        softSilence = sampleRate * config.softSilenceMs / 1000
        maxSegment = sampleRate * config.maxSegmentMs / 1000
    }

    /// Feed audio; returns the sample index to finalize through when an utterance ends.
    public mutating func feed(_ chunk: [Int16]) -> Int64? {
        pending.append(contentsOf: chunk)
        var cut: Int64? = nil
        var i = 0
        while pending.count - i >= frame {
            let f = pending[i..<(i + frame)]
            i += frame
            pos += Int64(frame)
            let sumSq = f.reduce(0.0) { $0 + Double($1) * Double($1) }
            let voiced = (sumSq / Double(frame)).squareRoot() > Self.voiceRMS
            if voiced {
                inSpeech = true
                quietRun = 0
                lastVoiceEnd = pos
            } else if inSpeech {
                quietRun += frame
            }
            guard inSpeech, cut == nil else { continue }
            segment += frame
            if quietRun >= silence || (segment >= softAfter && quietRun >= softSilence) {
                cut = lastVoiceEnd
                inSpeech = false; quietRun = 0; segment = 0
            } else if segment >= maxSegment {
                cut = pos
                segment = 0
            }
        }
        pending.removeFirst(i)
        return cut
    }
}

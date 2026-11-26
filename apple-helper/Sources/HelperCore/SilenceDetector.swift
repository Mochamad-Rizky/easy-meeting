/// Decides when the user has finished an utterance, since Apple dictation does
/// not finalize on pauses by itself. Fires once after `silenceMs` of quiet that
/// follows speech, and also every `maxSegmentMs` of non-stop speech.
public struct SilenceDetector: Sendable {
    /// RMS above this (≈ 0.01 full scale) counts as voice.
    public static let voiceRMS: Double = 328

    let silenceSamples: Int
    let maxSegmentSamples: Int
    var inSpeech = false
    var quietRun = 0
    var segment = 0

    public init(sampleRate: Int, silenceMs: Int, maxSegmentMs: Int) {
        silenceSamples = sampleRate * silenceMs / 1000
        maxSegmentSamples = sampleRate * maxSegmentMs / 1000
    }

    /// Feed a chunk; returns true when the current utterance should be finalized.
    public mutating func feed(_ chunk: [Int16]) -> Bool {
        guard !chunk.isEmpty else { return false }
        let sumSq = chunk.reduce(0.0) { $0 + Double($1) * Double($1) }
        let voiced = (sumSq / Double(chunk.count)).squareRoot() > Self.voiceRMS
        if voiced {
            inSpeech = true
            quietRun = 0
        } else if inSpeech {
            quietRun += chunk.count
        }
        if inSpeech { segment += chunk.count }
        if inSpeech && quietRun >= silenceSamples {
            inSpeech = false; quietRun = 0; segment = 0
            return true
        }
        if inSpeech && segment >= maxSegmentSamples {
            segment = 0
            return true
        }
        return false
    }
}

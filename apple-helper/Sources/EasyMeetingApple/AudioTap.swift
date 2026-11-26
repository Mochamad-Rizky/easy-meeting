// Captures what meeting apps play through a Core Audio process tap (macOS 14.2+),
// without touching the user's speakers, and hands it to the "them" dictation stream.
// Only the selected processes are tapped; Easy Meeting's own audio is never included.

import AVFoundation
import CoreAudio
import Foundation
import HelperCore

private func propertyAddress(_ selector: AudioObjectPropertySelector) -> AudioObjectPropertyAddress {
    AudioObjectPropertyAddress(mSelector: selector, mScope: kAudioObjectPropertyScopeGlobal, mElement: kAudioObjectPropertyElementMain)
}

private func check(_ status: OSStatus, _ what: String) throws {
    if status != noErr {
        throw NSError(domain: "tap", code: Int(status), userInfo: [NSLocalizedDescriptionKey: "\(what) failed (\(status))"])
    }
}

/// Every process Core Audio knows about, with whether it is playing audio right now.
func listAudioProcesses() -> [(id: AudioObjectID, app: AudioApp)] {
    var addr = propertyAddress(kAudioHardwarePropertyProcessObjectList)
    var size: UInt32 = 0
    guard AudioObjectGetPropertyDataSize(AudioObjectID(kAudioObjectSystemObject), &addr, 0, nil, &size) == noErr, size > 0 else { return [] }
    var ids = [AudioObjectID](repeating: 0, count: Int(size) / MemoryLayout<AudioObjectID>.size)
    guard AudioObjectGetPropertyData(AudioObjectID(kAudioObjectSystemObject), &addr, 0, nil, &size, &ids) == noErr else { return [] }
    let me = getpid()
    return ids.compactMap { id in
        var pid: pid_t = -1
        var pidSize = UInt32(MemoryLayout<pid_t>.size)
        var a = propertyAddress(kAudioProcessPropertyPID)
        guard AudioObjectGetPropertyData(id, &a, 0, nil, &pidSize, &pid) == noErr, pid != me, pid != getppid() else { return nil }
        var bundle: Unmanaged<CFString>?
        var bSize = UInt32(MemoryLayout<Unmanaged<CFString>?>.size)
        a = propertyAddress(kAudioProcessPropertyBundleID)
        let bundleId = AudioObjectGetPropertyData(id, &a, 0, nil, &bSize, &bundle) == noErr ? (bundle?.takeRetainedValue() as String? ?? "") : ""
        var running: UInt32 = 0
        var rSize = UInt32(MemoryLayout<UInt32>.size)
        a = propertyAddress(kAudioProcessPropertyIsRunningOutput)
        _ = AudioObjectGetPropertyData(id, &a, 0, nil, &rSize, &running)
        return (id, AudioApp(pid: pid, bundleId: bundleId, playing: running != 0))
    }
}

/// Bundle ids match by prefix so helper processes count: "com.google.Chrome" taps
/// "com.google.Chrome.helper", where Chrome actually plays Meet audio.
func matches(_ app: AudioApp, bundleIds: [String], pids: [Int32]) -> Bool {
    pids.contains(app.pid) || bundleIds.contains { !$0.isEmpty && app.bundleId.hasPrefix($0) }
}

final class AudioTap: @unchecked Sendable {
    private var tapID = AudioObjectID(kAudioObjectUnknown)
    private var deviceID = AudioObjectID(kAudioObjectUnknown)
    private var procID: AudioDeviceIOProcID?
    private let queue = DispatchQueue(label: "easymeeting.tap")
    private var converter: AVAudioConverter?
    private var monoFormat: AVAudioFormat?
    private let outFormat = AVAudioFormat(commonFormat: .pcmFormatInt16, sampleRate: 16000, channels: 1, interleaved: true)!

    /// Start tapping; `onAudio` receives 16 kHz mono PCM16 on a private queue, in order.
    func start(bundleIds: [String], pids: [Int32], onAudio: @escaping @Sendable ([Int16]) -> Void) throws -> [String] {
        stop()
        let targets = listAudioProcesses().filter { matches($0.app, bundleIds: bundleIds, pids: pids) }
        guard !targets.isEmpty else {
            throw NSError(domain: "tap", code: 1, userInfo: [NSLocalizedDescriptionKey: "no matching audio process"])
        }
        let desc = CATapDescription(stereoMixdownOfProcesses: targets.map(\.id))
        desc.uuid = UUID()
        desc.isPrivate = true
        desc.muteBehavior = .unmuted
        try check(AudioHardwareCreateProcessTap(desc, &tapID), "create tap")

        var fmt = AudioStreamBasicDescription()
        var fSize = UInt32(MemoryLayout<AudioStreamBasicDescription>.size)
        var a = propertyAddress(kAudioTapPropertyFormat)
        try check(AudioObjectGetPropertyData(tapID, &a, 0, nil, &fSize, &fmt), "read tap format")
        let rate = fmt.mSampleRate > 0 ? fmt.mSampleRate : 48000
        let channels = Int(max(fmt.mChannelsPerFrame, 1))
        let mono = AVAudioFormat(commonFormat: .pcmFormatFloat32, sampleRate: rate, channels: 1, interleaved: false)!
        monoFormat = mono
        converter = AVAudioConverter(from: mono, to: outFormat)

        let agg: [String: Any] = [
            kAudioAggregateDeviceNameKey: "Easy Meeting Tap",
            kAudioAggregateDeviceUIDKey: "dev.easymeeting.tap.\(desc.uuid.uuidString)",
            kAudioAggregateDeviceIsPrivateKey: true,
            kAudioAggregateDeviceIsStackedKey: false,
            kAudioAggregateDeviceTapAutoStartKey: true,
            kAudioAggregateDeviceTapListKey: [[kAudioSubTapUIDKey: desc.uuid.uuidString, kAudioSubTapDriftCompensationKey: true]],
        ]
        try check(AudioHardwareCreateAggregateDevice(agg as CFDictionary, &deviceID), "create aggregate device")

        let status = AudioDeviceCreateIOProcIDWithBlock(&procID, deviceID, queue) { [weak self] _, input, _, _, _ in
            guard let self else { return }
            let samples = self.mixToMono(input, channels: channels)
            if let pcm = self.convert(samples), !pcm.isEmpty { onAudio(pcm) }
        }
        try check(status, "create IO proc")
        try check(AudioDeviceStart(deviceID, procID), "start tap device")
        return targets.map { $0.app.bundleId.isEmpty ? "pid:\($0.app.pid)" : $0.app.bundleId }
    }

    private func mixToMono(_ list: UnsafePointer<AudioBufferList>, channels: Int) -> [Float] {
        let buffers = UnsafeMutableAudioBufferListPointer(UnsafeMutablePointer(mutating: list))
        guard let first = buffers.first, let data = first.mData else { return [] }
        if buffers.count > 1 {
            // Non-interleaved: one buffer per channel.
            let frames = Int(first.mDataByteSize) / MemoryLayout<Float>.size
            var out = [Float](repeating: 0, count: frames)
            for b in buffers {
                guard let p = b.mData?.assumingMemoryBound(to: Float.self) else { continue }
                for i in 0..<frames { out[i] += p[i] }
            }
            let scale = 1 / Float(buffers.count)
            return out.map { $0 * scale }
        }
        let p = data.assumingMemoryBound(to: Float.self)
        let total = Int(first.mDataByteSize) / MemoryLayout<Float>.size
        let ch = max(Int(first.mNumberChannels), channels > 0 ? 1 : 1)
        let frames = total / ch
        var out = [Float](repeating: 0, count: frames)
        for f in 0..<frames {
            var sum: Float = 0
            for c in 0..<ch { sum += p[f * ch + c] }
            out[f] = sum / Float(ch)
        }
        return out
    }

    private func convert(_ mono: [Float]) -> [Int16]? {
        guard let converter, let monoFormat, !mono.isEmpty,
              let inBuf = AVAudioPCMBuffer(pcmFormat: monoFormat, frameCapacity: AVAudioFrameCount(mono.count)) else { return nil }
        inBuf.frameLength = AVAudioFrameCount(mono.count)
        mono.withUnsafeBufferPointer { inBuf.floatChannelData![0].update(from: $0.baseAddress!, count: mono.count) }
        let cap = AVAudioFrameCount(Double(mono.count) * 16000 / monoFormat.sampleRate) + 32
        guard let outBuf = AVAudioPCMBuffer(pcmFormat: outFormat, frameCapacity: cap) else { return nil }
        var given = false
        _ = converter.convert(to: outBuf, error: nil) { _, status in
            if given { status.pointee = .noDataNow; return nil }
            given = true; status.pointee = .haveData; return inBuf
        }
        guard let p = outBuf.int16ChannelData else { return nil }
        return Array(UnsafeBufferPointer(start: p[0], count: Int(outBuf.frameLength)))
    }

    func stop() {
        if deviceID != kAudioObjectUnknown {
            if let procID {
                AudioDeviceStop(deviceID, procID)
                AudioDeviceDestroyIOProcID(deviceID, procID)
            }
            AudioHardwareDestroyAggregateDevice(deviceID)
        }
        if tapID != kAudioObjectUnknown { AudioHardwareDestroyProcessTap(tapID) }
        procID = nil
        deviceID = AudioObjectID(kAudioObjectUnknown)
        tapID = AudioObjectID(kAudioObjectUnknown)
        converter = nil
    }

    deinit { stop() }
}

import ReplayKit
import AVFoundation

/// Extensie de difuzare ReplayKit: scrie tot ecranul (și microfonul, dacă e pornit) într-un fișier MP4
/// în containerul de grup comun cu aplicația, de unde îl preia Biblioteca.
final class SampleHandler: RPBroadcastSampleHandler {
    private var writer: AVAssetWriter?
    private var video: AVAssetWriterInput?
    private var audio: AVAssetWriterInput?
    private var started = false
    private var url: URL?

    static let group = "group.tf.trom.pelicula"

    override func broadcastStarted(withSetupInfo setupInfo: [String: NSObject]?) {
        let base = FileManager.default.containerURL(forSecurityApplicationGroupIdentifier: Self.group)
            ?? FileManager.default.urls(for: .documentDirectory, in: .userDomainMask)[0]
        let dir = base.appendingPathComponent("Recordings", isDirectory: true)
        try? FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
        let f = DateFormatter(); f.dateFormat = "yyyyMMdd-HHmmss"; f.locale = Locale(identifier: "en_US_POSIX")
        url = dir.appendingPathComponent("PELICULA-\(f.string(from: Date())).mp4")
    }

    private func prepare(for buffer: CMSampleBuffer) -> Bool {
        guard let url = url, let pixel = CMSampleBufferGetImageBuffer(buffer) else { return false }
        let w = CVPixelBufferGetWidth(pixel), h = CVPixelBufferGetHeight(pixel)
        do {
            let wr = try AVAssetWriter(outputURL: url, fileType: .mp4)
            let v = AVAssetWriterInput(mediaType: .video, outputSettings: [
                AVVideoCodecKey: AVVideoCodecType.h264,
                AVVideoWidthKey: w, AVVideoHeightKey: h,
                AVVideoCompressionPropertiesKey: [AVVideoAverageBitRateKey: max(w * h * 4, 2_000_000)],
            ])
            v.expectsMediaDataInRealTime = true
            let a = AVAssetWriterInput(mediaType: .audio, outputSettings: [
                AVFormatIDKey: kAudioFormatMPEG4AAC, AVNumberOfChannelsKey: 1,
                AVSampleRateKey: 44_100, AVEncoderBitRateKey: 96_000,
            ])
            a.expectsMediaDataInRealTime = true
            if wr.canAdd(v) { wr.add(v) }
            if wr.canAdd(a) { wr.add(a) }
            guard wr.startWriting() else { return false }
            wr.startSession(atSourceTime: CMSampleBufferGetPresentationTimeStamp(buffer))
            writer = wr; video = v; audio = a; started = true
            return true
        } catch { return false }
    }

    override func processSampleBuffer(_ sampleBuffer: CMSampleBuffer, with sampleBufferType: RPSampleBufferType) {
        guard CMSampleBufferDataIsReady(sampleBuffer) else { return }
        switch sampleBufferType {
        case .video:
            if !started && !prepare(for: sampleBuffer) { return }
            if let v = video, v.isReadyForMoreMediaData, writer?.status == .writing { v.append(sampleBuffer) }
        case .audioMic:
            if started, let a = audio, a.isReadyForMoreMediaData, writer?.status == .writing { a.append(sampleBuffer) }
        default:
            break
        }
    }

    override func broadcastFinished() {
        guard let wr = writer, started else { return }
        video?.markAsFinished(); audio?.markAsFinished()
        let done = DispatchSemaphore(value: 0)
        wr.finishWriting { done.signal() }
        _ = done.wait(timeout: .now() + 10)
    }
}

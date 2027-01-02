import AVFoundation

enum FileAudioError: Error, Equatable {
    case noAudio
    case unreadable(String)
}

/// Потоковое чтение звуковой дорожки аудио- и видеофайла (всё, что умеет AVFoundation) в PCM 16 кГц mono float32 — то, что ждёт ядро.
/// Файл целиком в память не грузится: читаем буфер за буфером. Если дорожек несколько — AVFoundation их смешивает.
final class FileAudioReader {
    let duration: Double
    private let reader: AVAssetReader
    private let output: AVAssetReaderAudioMixOutput
    private var pending: [Float] = []
    private var pendingPos = 0
    private var ended = false

    private final class Box<T>: @unchecked Sendable { var value: T?; var error: Error? }

    /// `range` — читать только кусок файла (начало и длина в секундах); иначе весь файл.
    init(url: URL, range: (start: Double, length: Double)? = nil) throws {
        let asset = AVURLAsset(url: url)
        let box = Box<([AVAssetTrack], Int, Double)>()
        let sem = DispatchSemaphore(value: 0)
        Task.detached {
            do {
                let audio = try await asset.loadTracks(withMediaType: .audio)
                let all = try await asset.load(.tracks)
                let d = try await asset.load(.duration)
                box.value = (audio, all.count, d.isNumeric ? d.seconds : 0)
            } catch { box.error = error }
            sem.signal()
        }
        sem.wait()
        if let e = box.error { throw FileAudioError.unreadable(e.localizedDescription) }
        guard let (audio, total, dur) = box.value else { throw FileAudioError.unreadable("no tracks") }
        if audio.isEmpty { throw total == 0 ? FileAudioError.unreadable("no tracks") : FileAudioError.noAudio }
        duration = dur
        do { reader = try AVAssetReader(asset: asset) } catch { throw FileAudioError.unreadable(error.localizedDescription) }
        let settings: [String: Any] = [
            AVFormatIDKey: kAudioFormatLinearPCM, AVSampleRateKey: 16000, AVNumberOfChannelsKey: 1,
            AVLinearPCMBitDepthKey: 32, AVLinearPCMIsFloatKey: true, AVLinearPCMIsBigEndianKey: false, AVLinearPCMIsNonInterleaved: false,
        ]
        output = AVAssetReaderAudioMixOutput(audioTracks: audio, audioSettings: settings)
        output.alwaysCopiesSampleData = false
        guard reader.canAdd(output) else { throw FileAudioError.unreadable("cannot add output") }
        reader.add(output)
        if let r = range { reader.timeRange = CMTimeRange(start: CMTime(seconds: r.start, preferredTimescale: 600), duration: CMTime(seconds: r.length, preferredTimescale: 600)) }
        guard reader.startReading() else { throw FileAudioError.unreadable(reader.error?.localizedDescription ?? "startReading failed") }
    }

    deinit { if reader.status == .reading { reader.cancelReading() } }

    /// Записывает в `buf` до `cap` сэмплов; 0 — конец файла.
    func read(into buf: UnsafeMutablePointer<Float>, cap: Int) throws -> Int {
        var n = 0
        while n < cap {
            if pendingPos < pending.count {
                let k = min(cap - n, pending.count - pendingPos)
                pending.withUnsafeBufferPointer { src in (buf + n).update(from: src.baseAddress! + pendingPos, count: k) }
                pendingPos += k; n += k
                continue
            }
            if ended { break }
            guard let sb = output.copyNextSampleBuffer() else {
                ended = true
                if reader.status == .failed { throw FileAudioError.unreadable(reader.error?.localizedDescription ?? "read failed") }
                break
            }
            guard let block = CMSampleBufferGetDataBuffer(sb) else { continue }
            let bytes = CMBlockBufferGetDataLength(block)
            let count = bytes / MemoryLayout<Float>.size
            if count == 0 { continue }
            pending.removeAll(keepingCapacity: true); pendingPos = 0
            pending.append(contentsOf: repeatElement(0, count: count))
            let status = pending.withUnsafeMutableBytes { CMBlockBufferCopyDataBytes(block, atOffset: 0, dataLength: count * MemoryLayout<Float>.size, destination: $0.baseAddress!) }
            if status != kCMBlockBufferNoErr { throw FileAudioError.unreadable("block buffer error \(status)") }
        }
        return n
    }
}

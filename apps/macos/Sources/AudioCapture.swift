import AVFoundation
import Synchronization
import os
import CDictatorCore


struct AudioError: Error { let msg: String }

/// Движок живёт только на время записи. Tap-колбэк вызывает ядро (dc_capture_push_*): без аллокаций/локов/очередей.
final class AudioCapture {
    var onConfigChange: (() -> Void)?
    var onLimit: (() -> Void)?
    private var engine: AVAudioEngine?
    private var cap: OpaquePointer?
    private let limitFired = Atomic<Bool>(false)
    private var observer: NSObjectProtocol?
    var isRunning: Bool { engine != nil }

    func start(maxSeconds: Int) throws {
        let eng = AVAudioEngine()
        let input = eng.inputNode
        let fmt = input.outputFormat(forBus: 0)
        guard fmt.sampleRate > 0, fmt.channelCount > 0 else { throw AudioError(msg: "нет входного устройства") }
        let c = dc_capture_new(fmt.sampleRate, fmt.channelCount, UInt32(maxSeconds))!
        cap = c
        let chCount = fmt.channelCount
        limitFired.store(false, ordering: .relaxed)
        input.installTap(onBus: 0, bufferSize: 2048, format: fmt) { [weak self] buf, _ in
            guard let ch = buf.floatChannelData else { return }
            let raw = UnsafeRawPointer(ch).assumingMemoryBound(to: UnsafePointer<Float>?.self)
            dc_capture_push_planar(c, raw, chCount, Int(buf.frameLength))
            if dc_capture_limit_reached(c) != 0, let self, !self.limitFired.exchange(true, ordering: .relaxed) {
                DispatchQueue.main.async { self.onLimit?() }
            }
        }
        observer = NotificationCenter.default.addObserver(forName: .AVAudioEngineConfigurationChange, object: eng, queue: .main) { [weak self] _ in
            AppLog.w("аудио: конфигурация устройства изменилась")
            self?.onConfigChange?()
        }
        eng.prepare()
        do { try eng.start() } catch {
            input.removeTap(onBus: 0); cleanup(); throw error
        }
        engine = eng
    }

    /// RMS последнего буфера (читается UI-таймером только пока плашка видна).
    var level: Float { cap.map { dc_capture_level($0) } ?? 0 }

    /// Останавливает и полностью освобождает движок; возвращает записанное (16 кГц моно).
    func stop() -> [Float] {
        if let e = engine { e.inputNode.removeTap(onBus: 0); e.stop(); e.reset() }
        engine = nil
        var pcm: [Float] = []
        if let c = cap {
            let n = dc_capture_available(c)
            pcm = [Float](unsafeUninitializedCapacity: n) { b, count in count = dc_capture_read(c, b.baseAddress, n) }
        }
        cleanup()
        return pcm
    }

    private func cleanup() {
        if let o = observer { NotificationCenter.default.removeObserver(o); observer = nil }
        engine = nil
        // removeTap → engine.stop уже сделаны, но на всякий случай освобождаем capture отложенно: колбэк не может обратиться к освобождённой памяти.
        if let c = cap { cap = nil; DispatchQueue.global(qos: .utility).asyncAfter(deadline: .now() + 0.2) { dc_capture_free(c) } }
    }
}

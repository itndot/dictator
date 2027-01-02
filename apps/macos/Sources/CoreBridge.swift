import Foundation
import CDictatorCore

/// Тонкие обёртки над C API dictator-core. Вся логика (реестр языков, машина состояний, распознавание, ring/RMS) — в ядре.
struct LangInfo { let index: Int; let code: String; let nameRu: String; let nameEn: String; let region: Int; let file: String }

enum CoreRegistry {
    static let all: [LangInfo] = (0..<dc_lang_count()).map { i in
        LangInfo(index: Int(i), code: String(cString: dc_lang_code(i)), nameRu: String(cString: dc_lang_name_ru(i)), nameEn: String(cString: dc_lang_name_en(i)), region: Int(dc_lang_region(i)), file: String(cString: dc_lang_model_file(i)))
    }
    static func has(_ code: String) -> Bool { info(code) != nil }
    static func info(_ code: String) -> LangInfo? { all.first { $0.code.caseInsensitiveCompare(code) == .orderedSame } }
}

final class CoreEngine {
    private let p: OpaquePointer
    fileprivate var raw: OpaquePointer { p }
    init(modelsDir: String) {
        p = dc_engine_new(modelsDir)
        var v: Int32 = 0; var sz = MemoryLayout<Int32>.size
        if sysctlbyname("hw.perflevel0.physicalcpu", &v, &sz, nil, 0) == 0, v > 0 { dc_engine_set_threads(p, UInt32(v)) }
    }
    deinit { dc_engine_free(p) }
    func addDir(_ d: String) { dc_engine_add_dir(p, d) }
    func hasModel(_ lang: String) -> Bool { dc_engine_has_model(p, lang) != 0 }
    var isLoaded: Bool { dc_engine_is_loaded(p) != 0 }
    /// секунды, nil при ошибке
    func load(_ lang: String) -> (Double?, String) {
        var err = [CChar](repeating: 0, count: 512)
        let t = dc_engine_load(p, lang, &err, err.count)
        return (t < 0 ? nil : t, String(cString: err))
    }
    func unload() { dc_engine_unload(p) }
    /// Языки со скачанной моделью, по одному на язык (варианты письма вроде ar-EG не дублируются), в порядке реестра.
    func downloadedLanguages() -> [LangInfo] {
        var seen = Set<String>()
        return CoreRegistry.all.filter { l in
            let b = l.code.split(whereSeparator: { $0 == "-" || $0 == "_" })[0].lowercased()
            guard hasModel(l.code), !seen.contains(b) else { return false }
            seen.insert(b); return true
        }
    }
    /// Куски файла для определения языка: (начало, длина) в секундах.
    static func sampleRanges(duration: Double) -> [(start: Double, length: Double)] {
        var buf = [Double](repeating: 0, count: 16)
        let n = dc_detect_sample_ranges(duration, &buf, 8)
        return (0..<n).map { (buf[2 * $0], buf[2 * $0 + 1]) }
    }
    struct Detected { let code: String; let p: Float; let confident: Bool }
    /// Язык по кускам звука среди скачанных моделей; nil — ответа нет совсем (нет речи или одна модель). Фоновая очередь ASR.
    func detectLanguage(pieces: [[Float]]) -> Detected? {
        var err = [CChar](repeating: 0, count: 256), out = [CChar](repeating: 0, count: 40)
        var p: Float = 0
        var r: Int32 = -1
        var ptrs: [UnsafePointer<Float>?] = []
        var lens: [Int] = []
        func walk(_ i: Int, _ body: () -> Void) {
            if i == pieces.count { body(); return }
            pieces[i].withUnsafeBufferPointer { b in ptrs.append(b.baseAddress); lens.append(b.count); walk(i + 1, body) }
        }
        walk(0) { r = dc_engine_detect_language(p_(), ptrs, lens, ptrs.count, &out, out.count, &p, &err, err.count) }
        if r < 0 { AppLog.e("language detection failed: \(String(cString: err))") }
        let code = String(cString: out)
        return r >= 0 && !code.isEmpty ? Detected(code: code, p: p, confident: r == 1) : nil
    }
    private func p_() -> OpaquePointer { p }
    func transcribe(_ pcm: [Float], lang: String) -> (String?, String) {
        var err = [CChar](repeating: 0, count: 512)
        let r = pcm.withUnsafeBufferPointer { dc_engine_transcribe(p, lang, $0.baseAddress, $0.count, &err, err.count) }
        return (r.map { String(cString: $0) }, String(cString: err))
    }
}

/// Пауза задания на время диктовки (core/src/pause.rs). Хозяин — Controller: `set` при начале и конце диктовки, `waitParked` перед
/// своим распознаванием; рабочий поток файла встаёт сам между шагами ядра (`dc_transcribe_stream_gated`) и в `checkpoint`.
final class PauseGate: @unchecked Sendable {
    private let p: OpaquePointer = dc_pause_new()
    fileprivate var raw: OpaquePointer { p }
    deinit { dc_pause_free(p) }
    func set(_ want: Bool) { dc_pause_set(p, want ? 1 : 0) }
    var isRequested: Bool { dc_pause_is_requested(p) != 0 }
    var isParked: Bool { dc_pause_is_parked(p) != 0 }
    var parkCount: UInt64 { dc_pause_park_count(p) }
    func cancel() { dc_pause_cancel(p) }
    func finish() { dc_pause_finish(p) }
    /// true — рабочий поток стоит (или задание кончилось/отменено); false — лимит вышел (распознавать можно всё равно: движки разные).
    func waitParked(seconds: Double) -> Bool { dc_pause_wait_parked(p, UInt32(max(0, seconds) * 1000)) != 0 }
    /// Для рабочего потока между его собственными шагами. false — задание отменено.
    func checkpoint() -> Bool { dc_pause_checkpoint(p) != 0 }
}

/// Контекст расшифровки файла для C-колбэков ядра. Все вызовы идут на том потоке, где вызван `transcribeStream`.
final class StreamContext {
    let read: (UnsafeMutablePointer<Float>, Int) throws -> Int
    let progress: (Double) -> Bool
    var readError: Error?
    init(read: @escaping (UnsafeMutablePointer<Float>, Int) throws -> Int, progress: @escaping (Double) -> Bool) { self.read = read; self.progress = progress }
}

/// Результат расшифровки файла: сегменты со временем живут в ядре, форматирует тоже ядро (txt, markdown, srt, vtt, json).
final class CoreTranscript {
    private let p: OpaquePointer
    fileprivate init(_ p: OpaquePointer) { self.p = p }
    deinit { dc_transcript_free(p) }
    var count: Int { dc_transcript_count(p) }
    var duration: Double { dc_transcript_duration(p) }
    var language: String { String(cString: dc_transcript_language(p)) }
    func setPunct(bits: Int, lang: String) { dc_transcript_set_punct(p, UInt32(bits), lang) }
    func segment(_ i: Int) -> (start: Double, end: Double, text: String)? {
        var a = 0.0, b = 0.0
        guard let t = dc_transcript_segment(p, i, &a, &b) else { return nil }
        return (a, b, String(cString: t))
    }
    /// fmt: 0 txt, 1 markdown, 2 srt, 3 vtt, 4 json (см. TranscriptFormat).
    func format(_ fmt: TranscriptFormat, file: String, date: String, timestamps: Bool, ru: Bool) -> String {
        dc_transcript_format(p, Int32(fmt.rawValue), file, date, timestamps ? 1 : 0, ru ? 1 : 0).map { String(cString: $0) } ?? ""
    }
}

/// Номера совпадают с core/src/transcript.rs (Format::from_index).
enum TranscriptFormat: Int, CaseIterable {
    case txt = 0, markdown, srt, vtt, json
    var fileExtension: String { ["txt", "md", "srt", "vtt", "json"][rawValue] }
}

enum StreamOutcome { case done(CoreTranscript), cancelled, failed(String) }

extension CoreEngine {
    /// Расшифровывает поток звука целиком (минуты и часы). Блокирует вызывающий поток — только с фоновой очереди ASR.
    func transcribeStream(lang: String, _ ctx: StreamContext, gate: PauseGate? = nil) -> StreamOutcome {
        var err = [CChar](repeating: 0, count: 512)
        var out: OpaquePointer?
        let rd: DcReadFn = { user, buf, cap in
            let c = Unmanaged<StreamContext>.fromOpaque(user!).takeUnretainedValue()
            do { return Int64(try c.read(buf!, cap)) } catch { c.readError = error; return -1 }
        }
        let pr: DcProgressFn = { user, pos in
            let c = Unmanaged<StreamContext>.fromOpaque(user!).takeUnretainedValue()
            return c.progress(pos) ? 0 : 1
        }
        let rc = dc_transcribe_stream_gated(raw, lang, rd, pr, Unmanaged.passUnretained(ctx).toOpaque(), gate?.raw, &out, &err, err.count)
        switch rc {
        case 0: return out.map { .done(CoreTranscript($0)) } ?? .failed("no result")
        case 1: return .cancelled
        default: return .failed(ctx.readError.map { "\($0)" } ?? String(cString: err))
        }
    }
}

final class CoreMachine {
    private let p: OpaquePointer = dc_machine_new()
    deinit { dc_machine_free(p) }
    var state: Int32 { dc_machine_state(p) }
    var modelLoading: Bool = false { didSet { dc_machine_set_model_loading(p, modelLoading ? 1 : 0) } }
    var text: String { String(cString: dc_machine_text(p)) }
    var recents: [String] { (0..<dc_recents_count(p)).map { String(cString: dc_recents_get(p, $0)) } }
    func clearRecents() { dc_recents_clear(p) }

    func handle(_ event: Int32, arg: Int32 = 0, text: String? = nil) -> [DcCommand] {
        var out = [DcCommand](repeating: DcCommand(), count: 8)
        let n = dc_machine_handle(p, event, arg, text, &out, out.count)
        return Array(out.prefix(n))
    }
}

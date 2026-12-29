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
    func transcribe(_ pcm: [Float], lang: String) -> (String?, String) {
        var err = [CChar](repeating: 0, count: 512)
        let r = pcm.withUnsafeBufferPointer { dc_engine_transcribe(p, lang, $0.baseAddress, $0.count, &err, err.count) }
        return (r.map { String(cString: $0) }, String(cString: err))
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

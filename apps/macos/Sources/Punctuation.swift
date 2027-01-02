import Foundation

/// Знаки препинания: режимы меню и маска галочек. Сама обработка текста — в ядре (dc_punct_apply, core/src/punct.rs).
/// Биты совпадают с PunctOptions::BIT_* в ядре.
enum PunctBit: Int, CaseIterable {
    case final = 1, inner = 2, commas = 4, questionExclaim = 8, dashColon = 16, capital = 32
}
let punctAll = 63, punctNoFinal = 62, punctNone = 0

enum PunctMode: Equatable { case asRecognized, noFinalPeriod, none, custom }

func punctMode(bits: Int) -> PunctMode {
    switch bits { case punctAll: return .asRecognized; case punctNoFinal: return .noFinalPeriod; case punctNone: return .none; default: return .custom }
}
func punctBits(for mode: PunctMode, current: Int) -> Int {
    switch mode { case .asRecognized: return punctAll; case .noFinalPeriod: return punctNoFinal; case .none: return punctNone; case .custom: return current }
}
/// Ручное переключение одной галочки; значение приводится к 6 битам.
func punctToggled(_ bits: Int, _ bit: PunctBit) -> Int { (bits ^ bit.rawValue) & punctAll }

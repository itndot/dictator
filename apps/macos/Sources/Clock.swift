import Foundation

/// `3:07` или `1:02:03`.
func clock(_ sec: Double) -> String {
    let s = Int(max(0, sec).rounded())
    return s >= 3600 ? String(format: "%d:%02d:%02d", s / 3600, s / 60 % 60, s % 60) : String(format: "%d:%02d", s / 60, s % 60)
}

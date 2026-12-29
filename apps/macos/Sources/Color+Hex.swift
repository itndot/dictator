import AppKit

extension NSColor {
    /// "#RRGGBB" или "#RRGGBBAA"
    convenience init(hex: String) {
        var s = hex; if s.hasPrefix("#") { s.removeFirst() }
        var v: UInt64 = 0; Scanner(string: s).scanHexInt64(&v)
        let a: CGFloat, r: CGFloat, g: CGFloat, b: CGFloat
        if s.count == 8 { r = CGFloat((v >> 24) & 0xFF) / 255; g = CGFloat((v >> 16) & 0xFF) / 255; b = CGFloat((v >> 8) & 0xFF) / 255; a = CGFloat(v & 0xFF) / 255 }
        else { r = CGFloat((v >> 16) & 0xFF) / 255; g = CGFloat((v >> 8) & 0xFF) / 255; b = CGFloat(v & 0xFF) / 255; a = 1 }
        self.init(srgbRed: r, green: g, blue: b, alpha: a)
    }
}
func cg(_ v: Double) -> CGFloat { CGFloat(v) }
func curve(_ c: [Double]) -> CAMediaTimingFunction { CAMediaTimingFunction(controlPoints: Float(c[0]), Float(c[1]), Float(c[2]), Float(c[3])) }
import QuartzCore

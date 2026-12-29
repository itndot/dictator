// Знак «it&.» как векторные контуры (без шрифтов в SVG): docs/media/itand-light.svg (тёмный текст) и itand-dark.svg (светлый текст).
// Амперсанд всегда #00AEEF. swift scripts/make-brand-svg.swift <папка>
import AppKit
let out = CommandLine.arguments.count > 1 ? CommandLine.arguments[1] : "."
let blue = "#00AEEF"
let font = NSFont.systemFont(ofSize: 100, weight: .heavy) as CTFont
let tracking: CGFloat = -0.08 * 100      // letter-spacing -0.08em
let chars = Array("it&.".utf16)
var glyphs = [CGGlyph](repeating: 0, count: chars.count)
CTFontGetGlyphsForCharacters(font, chars, &glyphs, chars.count)
var adv = [CGSize](repeating: .zero, count: chars.count)
CTFontGetAdvancesForGlyphs(font, .horizontal, glyphs, &adv, chars.count)
var x: CGFloat = 0
var parts: [(String, String)] = []   // (path d, fill role)
var minX: CGFloat = .infinity, maxX: CGFloat = -.infinity, minY: CGFloat = .infinity, maxY: CGFloat = -.infinity
func svgPath(_ p: CGPath) -> String {
    var s = ""
    p.applyWithBlock { e in
        let pt = e.pointee.points
        switch e.pointee.type {
        case .moveToPoint: s += "M\(f(pt[0].x)) \(f(pt[0].y))"
        case .addLineToPoint: s += "L\(f(pt[0].x)) \(f(pt[0].y))"
        case .addQuadCurveToPoint: s += "Q\(f(pt[0].x)) \(f(pt[0].y)) \(f(pt[1].x)) \(f(pt[1].y))"
        case .addCurveToPoint: s += "C\(f(pt[0].x)) \(f(pt[0].y)) \(f(pt[1].x)) \(f(pt[1].y)) \(f(pt[2].x)) \(f(pt[2].y))"
        case .closeSubpath: s += "Z"
        @unknown default: break }
    }
    return s
}
func f(_ v: CGFloat) -> String { String(format: "%.2f", v) }
for i in 0..<chars.count {
    guard let g = CTFontCreatePathForGlyph(font, glyphs[i], nil) else { continue }
    // сдвиг по x и переворот по y (SVG вниз)
    var t = CGAffineTransform(a: 1, b: 0, c: 0, d: -1, tx: x, ty: 0)
    let moved = g.copy(using: &t)!
    let b = moved.boundingBoxOfPath
    minX = min(minX, b.minX); maxX = max(maxX, b.maxX); minY = min(minY, b.minY); maxY = max(maxY, b.maxY)
    parts.append((svgPath(moved), chars[i] == 38 ? "amp" : "text"))
    x += adv[i].width + tracking
}
let pad: CGFloat = 4
let vb = "\(f(minX - pad)) \(f(minY - pad)) \(f(maxX - minX + 2 * pad)) \(f(maxY - minY + 2 * pad))"
let w = Int((maxX - minX + 2 * pad) * 0.42), h = Int((maxY - minY + 2 * pad) * 0.42)
for (name, textColor) in [("itand-light", "#1A1B20"), ("itand-dark", "#F4EFE6")] {
    var s = "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"\(vb)\" width=\"\(w)\" height=\"\(h)\" role=\"img\" aria-label=\"it&amp;.\"><title>it&amp;.</title>\n"
    for (d, role) in parts { s += "<path fill=\"\(role == "amp" ? blue : textColor)\" d=\"\(d)\"/>\n" }
    s += "</svg>\n"
    try! s.write(toFile: out + "/" + name + ".svg", atomically: true, encoding: .utf8)
}
print("ok \(vb)")

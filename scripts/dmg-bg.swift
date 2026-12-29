// Фон окна установщика (векторная отрисовка): графит + тёплая стрелка между значком приложения и папкой Applications.
// swift scripts/dmg-bg.swift <выходная папка>  → background.png (640×400), background@2x.png (1280×800, 144 dpi)
import AppKit
let W: CGFloat = 640, H: CGFloat = 400
let out = CommandLine.arguments.count > 1 ? CommandLine.arguments[1] : "."
func hex(_ s: UInt32, _ a: CGFloat = 1) -> NSColor { NSColor(srgbRed: CGFloat((s >> 16) & 255) / 255, green: CGFloat((s >> 8) & 255) / 255, blue: CGFloat(s & 255) / 255, alpha: a) }

func draw(_ scale: Int, to path: String) {
    let rep = NSBitmapImageRep(bitmapDataPlanes: nil, pixelsWide: Int(W) * scale, pixelsHigh: Int(H) * scale, bitsPerSample: 8, samplesPerPixel: 4, hasAlpha: true, isPlanar: false, colorSpaceName: .deviceRGB, bytesPerRow: 0, bitsPerPixel: 0)!
    rep.size = NSSize(width: W, height: H)   // 2x → 144 dpi
    NSGraphicsContext.saveGraphicsState()
    let g = NSGraphicsContext(bitmapImageRep: rep)!; NSGraphicsContext.current = g
    let c = g.cgContext
    // фон: вертикальный графитовый градиент
    NSGradient(colors: [hex(0x23252C), hex(0x15161B)])!.draw(in: NSRect(x: 0, y: 0, width: W, height: H), angle: -90)
    // мягкое свечение за стрелкой (радиальный градиент до нуля)
    let glow = CGGradient(colorsSpace: CGColorSpaceCreateDeviceRGB(), colors: [hex(0xF4B860, 0.20).cgColor, hex(0xF4B860, 0).cgColor] as CFArray, locations: [0, 1])!
    c.drawRadialGradient(glow, startCenter: CGPoint(x: W / 2, y: H - 190), startRadius: 0, endCenter: CGPoint(x: W / 2, y: H - 190), endRadius: 170, options: [])
    // светлые плитки под значками: подписи Finder в оконном режиме всегда тёмные и на графите не читались бы
    for cx in [170.0, 470.0] as [CGFloat] {
        let card = NSBezierPath(roundedRect: NSRect(x: cx - 100, y: H - 300, width: 200, height: 206), xRadius: 22, yRadius: 22)
        c.saveGState(); c.setShadow(offset: CGSize(width: 0, height: -4), blur: 18, color: NSColor.black.withAlphaComponent(0.45).cgColor)
        hex(0xDADCE2).setFill(); card.fill(); c.restoreGState()
    }
    // стрелка между значками (центр значков по вертикали: 190 pt сверху)
    let cy: CGFloat = H - 190
    let x0: CGFloat = 282, x1: CGFloat = 358
    c.setShadow(offset: .zero, blur: 16, color: hex(0xF4B860, 0.5).cgColor)
    hex(0xF4B860).setStroke()
    let arrow = NSBezierPath(); arrow.lineWidth = 7; arrow.lineCapStyle = .round; arrow.lineJoinStyle = .round
    arrow.move(to: NSPoint(x: x0, y: cy)); arrow.line(to: NSPoint(x: x1, y: cy))
    arrow.move(to: NSPoint(x: x1 - 20, y: cy + 20)); arrow.line(to: NSPoint(x: x1, y: cy)); arrow.line(to: NSPoint(x: x1 - 20, y: cy - 20))
    arrow.stroke()
    NSGraphicsContext.restoreGraphicsState()
    try! rep.representation(using: .png, properties: [:])!.write(to: URL(fileURLWithPath: path))
}
draw(1, to: out + "/background.png"); draw(2, to: out + "/background@2x.png")
print("ok")

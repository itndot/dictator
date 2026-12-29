// swift scripts/tray-render.swift <каталог assets/tray-candidates> — рендерит idle/rec в PNG @1x/@2x/@8x-превью и монтаж _all.png
import AppKit
let dir = CommandLine.arguments[1]
func render(_ svg: String, scale: CGFloat) -> NSBitmapImageRep? {
    guard let img = NSImage(contentsOfFile: svg) else { return nil }
    let px = Int(18 * scale)
    let rep = NSBitmapImageRep(bitmapDataPlanes: nil, pixelsWide: px, pixelsHigh: px, bitsPerSample: 8, samplesPerPixel: 4, hasAlpha: true, isPlanar: false, colorSpaceName: .deviceRGB, bytesPerRow: 0, bitsPerPixel: 0)!
    NSGraphicsContext.saveGraphicsState()
    NSGraphicsContext.current = NSGraphicsContext(bitmapImageRep: rep)
    NSGraphicsContext.current?.imageInterpolation = .high
    img.draw(in: NSRect(x: 0, y: 0, width: px, height: px))
    NSGraphicsContext.restoreGraphicsState()
    return rep
}
let fm = FileManager.default
let files = try! fm.contentsOfDirectory(atPath: dir).filter { $0.hasSuffix("-idle.svg") }.sorted()
for f in files {
    let base = String(f.dropLast("-idle.svg".count))
    for st in ["idle", "rec"] {
        for (sc, suf) in [(1.0, ""), (2.0, "@2x")] {
            if let r = render("\(dir)/\(base)-\(st).svg", scale: CGFloat(sc)), let d = r.representation(using: .png, properties: [:]) { try! d.write(to: URL(fileURLWithPath: "\(dir)/\(base)-\(st)\(suf).png")) }
        }
    }
}
// монтаж: на светлом и тёмном менюбаре, 1x-размер (2x пикселей), и ×8 увеличение; idle и rec, с номерами
let n = files.count, cell = 200, W = n * cell, H = 560
let rep = NSBitmapImageRep(bitmapDataPlanes: nil, pixelsWide: W, pixelsHigh: H, bitsPerSample: 8, samplesPerPixel: 4, hasAlpha: true, isPlanar: false, colorSpaceName: .deviceRGB, bytesPerRow: 0, bitsPerPixel: 0)!
NSGraphicsContext.saveGraphicsState(); NSGraphicsContext.current = NSGraphicsContext(bitmapImageRep: rep)
NSColor(white: 0.93, alpha: 1).setFill(); NSRect(x: 0, y: H - 280, width: W, height: 280).fill()
NSColor(white: 0.16, alpha: 1).setFill(); NSRect(x: 0, y: 0, width: W, height: H - 280).fill()
func tinted(_ rep: NSBitmapImageRep, _ c: NSColor) -> NSImage {
    let im = NSImage(size: NSSize(width: rep.pixelsWide, height: rep.pixelsHigh)); im.addRepresentation(rep)
    let out = NSImage(size: im.size); out.lockFocus()
    im.draw(at: .zero, from: .zero, operation: .sourceOver, fraction: 1); c.set(); NSRect(origin: .zero, size: im.size).fill(using: .sourceAtop); out.unlockFocus(); return out
}
let red = NSColor(srgbRed: 1, green: 0.353, blue: 0.278, alpha: 1)
for (i, f) in files.enumerated() {
    let base = String(f.dropLast("-idle.svg".count))
    let x0 = CGFloat(i * cell)
    for (band, bg) in [(0, NSColor.black), (1, NSColor.white)] {
        let yBase = band == 0 ? CGFloat(H - 280) : 0   // светлая сверху, тёмная снизу
        for (j, st) in ["idle", "rec"].enumerated() {
            guard let r1 = render("\(dir)/\(base)-\(st).svg", scale: 8) else { continue }
            let small = render("\(dir)/\(base)-\(st).svg", scale: 2)!
            let ink: NSColor = band == 0 ? .black : .white
            // реальный размер (18 pt @2x = 36 px), рядом ×8 (144 px)
            tinted(small, ink).draw(at: NSPoint(x: x0 + 20 + CGFloat(j) * 70, y: yBase + 220), from: .zero, operation: .sourceOver, fraction: 1)
            let big = tinted(r1, ink)
            if j == 0 { big.draw(in: NSRect(x: x0 + 28, y: yBase + 40, width: 144, height: 144), from: .zero, operation: .sourceOver, fraction: 1) }
            _ = bg
        }
        let label = "\(i + 1)" as NSString
        label.draw(at: NSPoint(x: x0 + 8, y: yBase + 8), withAttributes: [.font: NSFont.boldSystemFont(ofSize: 18), .foregroundColor: band == 0 ? NSColor.darkGray : NSColor.lightGray])
    }
}
NSGraphicsContext.restoreGraphicsState()
try! rep.representation(using: .png, properties: [:])!.write(to: URL(fileURLWithPath: "\(dir)/_all.png"))
print("rendered \(n) concepts")

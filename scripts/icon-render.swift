// Вырезает плитку из исходника по границам тёмной области, накладывает squircle-маску и вписывает в 1024×1024 (плитка 824×824).
// swift scripts/icon-render.swift <src.png> <out.png>
import AppKit
let a = CommandLine.arguments
guard let img = NSImage(contentsOfFile: a[1]), let cgSrc = img.cgImage(forProposedRect: nil, context: nil, hints: nil) else { fatalError("нет исходника") }
let W = cgSrc.width, H = cgSrc.height
// пиксели в RGBA
var px = [UInt8](repeating: 0, count: W * H * 4)
let cs = CGColorSpaceCreateDeviceRGB()
let ctx0 = CGContext(data: &px, width: W, height: H, bitsPerComponent: 8, bytesPerRow: W * 4, space: cs, bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)!
ctx0.draw(cgSrc, in: CGRect(x: 0, y: 0, width: W, height: H))
func lum(_ x: Int, _ y: Int) -> Int { let i = (y * W + x) * 4; return (Int(px[i]) * 3 + Int(px[i + 1]) * 6 + Int(px[i + 2])) / 10 }
// тёмная плитка: яркость < 90; граница — по строке/столбцу через центр (устойчиво к тени снаружи)
var l = W, r = 0, t = H, b = 0
for y in 0..<H { for x in 0..<W where lum(x, y) < 70 { l = min(l, x); r = max(r, x); t = min(t, y); b = max(b, y) } }
let inset = 6   // срезать мягкий край/блик на границе
let crop = CGRect(x: l + inset, y: t + inset, width: r - l - 2 * inset, height: b - t - 2 * inset)
print("tile bbox x \(l)…\(r), y \(t)…\(b) → crop \(crop)")
guard let tile = cgSrc.cropping(to: crop) else { fatalError("crop") }
let S = 1024, T: CGFloat = 824
let out = CGContext(data: nil, width: S, height: S, bitsPerComponent: 8, bytesPerRow: 0, space: cs, bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)!
let rect = CGRect(x: (CGFloat(S) - T) / 2, y: (CGFloat(S) - T) / 2, width: T, height: T)
// squircle: суперэллипс |x|^n + |y|^n = 1, n = 5 (близко к форме иконок macOS)
let path = CGMutablePath(); let n = 5.0; let steps = 720
for i in 0...steps {
    let th = Double(i) / Double(steps) * 2 * .pi
    let c = cos(th), s = sin(th)
    let x = pow(abs(c), 2 / n) * (c < 0 ? -1 : 1), y = pow(abs(s), 2 / n) * (s < 0 ? -1 : 1)
    let p = CGPoint(x: rect.midX + CGFloat(x) * T / 2, y: rect.midY + CGFloat(y) * T / 2)
    i == 0 ? path.move(to: p) : path.addLine(to: p)
}
path.closeSubpath()
out.addPath(path); out.clip()
out.interpolationQuality = .high
out.draw(tile, in: rect)
let res = out.makeImage()!
let rep = NSBitmapImageRep(cgImage: res)
try! rep.representation(using: .png, properties: [:])!.write(to: URL(fileURLWithPath: a[2]))
print("icon -> \(a[2])")

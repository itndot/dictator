// Снимает кадры демо-анимации через WKWebView (быстро и без внешнего браузера):
//   swift scripts/demo-frames.swift <demo.html> <ui: en|ru> <mode: multi|single> <fps> <папка>
// Печатает число кадров. Кадры — PNG 2x (1520×760), собирает их scripts/make-demo.py.
import AppKit
import WebKit
let a = CommandLine.arguments
guard a.count == 6 else { fputs("usage\n", stderr); exit(2) }
let page = a[1], ui = a[2], mode = a[3], fps = Double(a[4])!, outDir = a[5]
let app = NSApplication.shared; app.setActivationPolicy(.accessory)
let wv = WKWebView(frame: NSRect(x: 0, y: 0, width: 760, height: 380))
let win = NSWindow(contentRect: wv.frame, styleMask: [.borderless], backing: .buffered, defer: false)
win.contentView = wv; win.setFrameOrigin(NSPoint(x: -4000, y: -4000)); win.orderBack(nil)
final class Nav: NSObject, WKNavigationDelegate { var done: (() -> Void)?; func webView(_ w: WKWebView, didFinish n: WKNavigation!) { done?() } }
let nav = Nav(); wv.navigationDelegate = nav
func url(_ t: Int) -> URL {
    var c = URLComponents(url: URL(fileURLWithPath: page), resolvingAgainstBaseURL: false)!
    c.queryItems = [.init(name: "t", value: String(t)), .init(name: "ui", value: ui), .init(name: "mode", value: mode)]
    return c.url!
}
func load(_ t: Int, _ then: @escaping () -> Void) { nav.done = then; wv.loadFileURL(url(t), allowingReadAccessTo: URL(fileURLWithPath: page).deletingLastPathComponent()) }
var n = 0, total = 0
func next() {
    let ms = Int(Double(n) * 1000 / fps)
    if ms >= total { print(n); exit(0) }
    load(ms) {
        DispatchQueue.main.asyncAfter(deadline: .now() + 0.04) {
            let cfg = WKSnapshotConfiguration(); cfg.rect = wv.bounds; cfg.snapshotWidth = 1520
            wv.takeSnapshot(with: cfg) { img, err in
                guard let img, let tiff = img.tiffRepresentation, let rep = NSBitmapImageRep(data: tiff), let png = rep.representation(using: .png, properties: [:]) else { fputs("snapshot failed \(String(describing: err))\n", stderr); exit(1) }
                try! png.write(to: URL(fileURLWithPath: outDir + String(format: "/f%04d.png", n)))
                n += 1; next()
            }
        }
    }
}
load(0) { wv.evaluateJavaScript("window.TOTAL") { v, _ in total = (v as? Int) ?? 0; if total == 0 { fputs("no TOTAL\n", stderr); exit(1) }; next() } }
app.run()

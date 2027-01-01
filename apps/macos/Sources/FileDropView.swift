import AppKit
import UniformTypeIdentifiers

/// Прозрачная накладка на кнопку в строке меню: принимает перетаскиваемый аудио- или видеофайл.
/// Обычные клики и меню передаются кнопке под ней.
final class FileDropView: NSView {
    var onDrop: ((URL) -> Void)?

    override init(frame: NSRect) { super.init(frame: frame); registerForDraggedTypes([.fileURL]) }
    required init?(coder: NSCoder) { nil }

    private func mediaURL(_ info: NSDraggingInfo) -> URL? {
        let opts: [NSPasteboard.ReadingOptionKey: Any] = [.urlReadingFileURLsOnly: true]
        guard let urls = info.draggingPasteboard.readObjects(forClasses: [NSURL.self], options: opts) as? [URL] else { return nil }
        return urls.first(where: isMediaFile)
    }
    override func draggingEntered(_ sender: NSDraggingInfo) -> NSDragOperation { mediaURL(sender) == nil ? [] : .copy }
    override func performDragOperation(_ sender: NSDraggingInfo) -> Bool {
        guard let u = mediaURL(sender) else { return false }
        onDrop?(u); return true
    }
    // клики — кнопке под накладкой (она показывает меню)
    override func mouseDown(with event: NSEvent) { superview?.mouseDown(with: event) }
    override func rightMouseDown(with event: NSEvent) { superview?.rightMouseDown(with: event) }
}

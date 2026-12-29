import AppKit

/// Полный снимок NSPasteboard: все items и все типы.
public struct PasteboardSnapshot {
    let items: [[(NSPasteboard.PasteboardType, Data)]]

    public init(_ pb: NSPasteboard) {
        items = (pb.pasteboardItems ?? []).map { item in
            item.types.compactMap { t in item.data(forType: t).map { (t, $0) } }
        }
    }
    public func restore(to pb: NSPasteboard) {
        pb.clearContents()
        let objs: [NSPasteboardItem] = items.compactMap { pairs in
            if pairs.isEmpty { return nil }
            let it = NSPasteboardItem()
            for (t, d) in pairs { it.setData(d, forType: t) }
            return it
        }
        if !objs.isEmpty { pb.writeObjects(objs) }
    }
    public var itemCount: Int { items.count }
}

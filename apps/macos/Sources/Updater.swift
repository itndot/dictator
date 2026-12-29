import AppKit
import Sparkle

/// Обновления через Sparkle 2. Если адрес фида — заглушка, Sparkle не создаётся вовсе: ни таймеров, ни сети.
final class Updater: NSObject, SPUUpdaterDelegate {
    private var controller: SPUStandardUpdaterController?
    static var feedURL: String? { Bundle.main.object(forInfoDictionaryKey: "SUFeedURL") as? String }
    var configured: Bool { guard let f = Self.feedURL, !f.isEmpty else { return false }; return !f.contains("example.invalid") }

    override init() {
        super.init()
        if configured { controller = SPUStandardUpdaterController(startingUpdater: true, updaterDelegate: self, userDriverDelegate: nil) }
    }

    var automatic: Bool {
        get { controller?.updater.automaticallyChecksForUpdates ?? false }
        set { controller?.updater.automaticallyChecksForUpdates = newValue }
    }

    func checkInBackground() { controller?.updater.checkForUpdatesInBackground() }

    func checkForUpdates() {
        NSApp.activate(ignoringOtherApps: true)
        guard let c = controller else {
            let a = NSAlert(); a.messageText = T.Strings.updatesNotConfigured; a.informativeText = T.Strings.updatesNotConfiguredInfo; a.runModal(); return
        }
        AppLog.i("обновления: проверка запущена")
        c.checkForUpdates(nil)
    }

    // MARK: делегат — только для лога
    func updater(_ updater: SPUUpdater, didFindValidUpdate item: SUAppcastItem) { AppLog.i("обновления: найдена версия \(item.displayVersionString) (build \(item.versionString))") }
    func updaterDidNotFindUpdate(_ updater: SPUUpdater, error: any Error) { AppLog.i("обновления: новых версий нет") }
    func updater(_ updater: SPUUpdater, didAbortWithError error: any Error) { AppLog.e("обновления: ошибка: \(error.localizedDescription)") }
    func updater(_ updater: SPUUpdater, willInstallUpdate item: SUAppcastItem) { AppLog.i("обновления: установка версии \(item.displayVersionString)") }
    func updater(_ updater: SPUUpdater, didFinishUpdateCycleFor updateCheck: SPUUpdateCheck, error: (any Error)?) {
        if let error { AppLog.w("обновления: цикл завершён с ошибкой: \(error.localizedDescription)") }
    }
}

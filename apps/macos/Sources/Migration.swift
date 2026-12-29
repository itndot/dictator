import Foundation

/// Пользовательские ключи, переносимые со старого bundle id (local.dictator) на ru.itndot.dictator. Sparkle-ключи (SU*) не переносим.
let migratedKeys = ["language", "trailingSpace", "sounds", "hotkeyCode", "hotkeyMods", "auxKeyCode"]
let oldBundleDomain = "local.dictator"

/// Чистая функция: что скопировать. Только если у нового домена нет ни одного пользовательского ключа, а у старого есть.
func defaultsToMigrate(old: [String: Any]?, new: [String: Any]?) -> [String: Any] {
    guard let old else { return [:] }
    if let new, migratedKeys.contains(where: { new[$0] != nil }) { return [:] }
    return old.filter { migratedKeys.contains($0.key) }
}

struct MigrationResult { var copied = 0; var registerLogin = false }

/// Автозапуск надо зарегистрировать для нового id, если пользователь раньше его настраивал (loginConfigured в старых настройках).
func shouldRegisterLoginAfterMigration(old: [String: Any]?, moved: [String: Any]) -> Bool {
    !moved.isEmpty && (old?["loginConfigured"] as? Bool) == true
}

func migrateOldDefaults() -> MigrationResult {
    let id = Bundle.main.bundleIdentifier ?? ""
    guard id != oldBundleDomain else { return MigrationResult() }
    let d = UserDefaults.standard
    let old = d.persistentDomain(forName: oldBundleDomain)
    let moved = defaultsToMigrate(old: old, new: d.persistentDomain(forName: id))
    for (k, v) in moved { d.set(v, forKey: k) }
    let reg = shouldRegisterLoginAfterMigration(old: old, moved: moved)
    if reg { d.set(true, forKey: "loginConfigured") }
    return MigrationResult(copied: moved.count, registerLogin: reg)
}

/// Чистая логика устаревшей модели: метка «<размер> <sha>» рядом с .tzf (пишется при докачке) против записи манифеста текущей версии.
/// Нет метки (модель положена вручную/fetch-models.sh) или нет записи в манифесте — не трогаем.
func modelIsStale(meta: String?, expectedSize: Int64?, expectedSha: String?) -> Bool {
    guard let meta, let expectedSize, let expectedSha else { return false }
    return meta.trimmingCharacters(in: .whitespacesAndNewlines) != "\(expectedSize) \(expectedSha)"
}

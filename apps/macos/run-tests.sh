#!/bin/bash
# Тесты macOS-части + ядра: apps/macos/run-tests.sh
set -e
ROOT="$(cd "$(dirname "$0")/../.." && pwd)"; cd "$ROOT"
export PATH=/opt/homebrew/opt/rustup/bin:$PATH
(cd core && cargo test --release 2>&1 | grep -E "^test |test result")
swiftc -O -swift-version 5 -target arm64-apple-macos15.0 apps/macos/Tests/main.swift apps/macos/Sources/PasteboardSnapshot.swift apps/macos/Sources/SecureInput.swift apps/macos/Sources/Migration.swift apps/macos/Sources/Log.swift apps/macos/Sources/LearnLogic.swift apps/macos/Sources/Hotkey.swift apps/macos/Sources/Settings.swift apps/macos/Sources/Loc.swift apps/macos/Sources/Punctuation.swift apps/macos/Sources/Clock.swift apps/macos/Sources/Color+Hex.swift apps/macos/Sources/Generated/Tokens.swift -framework AppKit -o build/dictator-tests
./build/dictator-tests
# Пауза файла на время диктовки (нужна тестовая сборка с другим bundle id): PAUSE_TEST_APP=<Dictator.app> apps/macos/run-tests.sh
[ -z "$PAUSE_TEST_APP" ] || apps/macos/test-pause-file.sh "$PAUSE_TEST_APP"

# Сборка RmDesktop

## macOS

```bash
npm install --legacy-peer-deps
npx tauri build
```

Результат:
- `src-tauri/target/release/bundle/macos/RmDesktop.app` — приложение
- `src-tauri/target/release/bundle/dmg/RmDesktop_*.dmg` — установщик

## Windows (portable exe)

### На машине с Windows:

```cmd
npm install --legacy-peer-deps
npx tauri build
```

Результат:
- `src-tauri/target/release/bundle/nsis/RmDesktop_*.exe` — установщик (NSIS)
- `src-tauri/target/release/rm-desktop.exe` — portable exe (без установки)

### Через GitHub Actions:

Запушьте тег `v*` или запустите workflow вручную:
```bash
git tag v0.1.0
git push origin v0.1.0
```

Артефакты будут доступны в разделе Actions → Artifacts.

## Кросс-компиляция (macOS → Windows)

Прямая кросс-компиляция Tauri для Windows с macOS затруднена из-за зависимостей WebView2 и MSVC. Используйте:

1. **GitHub Actions** — надёжный способ (рекомендуется)
2. **Виртуальная машина** с Windows + Visual Studio Build Tools
3. **Docker** с Windows SDK (экспериментально)

## Требования

- Node.js 18+
- Rust 1.70+
- На Windows: Visual Studio Build Tools или Visual Studio с компонентом "Desktop development with C++"

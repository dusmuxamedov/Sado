# Sado — офлайн-клавиатура и диктовка для Windows и Android

[Oʻzbek](README.md) · [Русский](README-RU.md) · [English](README-EN.md)

**Sado — приложение для преобразования узбекской речи в текст, которое полностью работает офлайн, без телеметрии и с открытым исходным кодом.**

- Windows 10/11 **x64**: трей-приложение.
- Android 8.0+ **arm64-v8a**: голосовая клавиатура и APK.
- Релиз: <https://github.com/dusmuxamedov/Sado/releases/tag/v0.1.0>
- Код: <https://github.com/dusmuxamedov/Sado>

После первой загрузки моделей интернет не нужен: речь распознаётся только на вашем устройстве.

---

## Возможности

- Узбекская речь → текст.
- Три варианта письменности:
  - новый латинский алфавит 2026: `Ö Ğ Ş Ç`;
  - старый латинский алфавит 1995: `oʻ gʻ sh ch`;
  - кириллица.
- Русские и английские слова внутри узбекской речи выводятся в своей письменности в кавычках: `"вообще"`, `"короче"`, `"deadline"`.
- Личный словарь, шаблоны и голосовые команды: `новая строка`, `абзац`, `удали` и др.
- Windows: глобальные горячие клавиши, трей, плавающая панель, вставка текста.
- Android: **голосовая клавиатура Sado**, плитка Quick Settings и опциональная плавающая кнопка.

Языки интерфейса: узбекский (по умолчанию), русский, английский.

---

## Безопасность и приватность

- **Нет телеметрии**, аналитики, рекламы, аккаунтов и облачной синхронизации.
- **Аудио не сохраняется** на диск; оно обрабатывается в памяти во время диктовки.
- **История выключена по умолчанию** и хранится локально в SQLite, только если вы её включите.
- **Сеть используется только для загрузки моделей** по явному нажатию кнопки или для офлайн-импорта `.gz`.
- Каждый файл модели проверяется по SHA-256.
- В Android минимальные разрешения: микрофон, уведомления, foreground service и опциональный overlay. Нет SMS, контактов, геолокации, камеры, звонков и AccessibilityService.
- Вставка текста в Android выполняется через обычный IME, а не через AccessibilityService.
- Код Sado — MIT; TinyASR — Apache-2.0; Silero VAD — MIT; Noto Sans — SIL OFL 1.1. См. `LICENSE`, `NOTICE`, `llms.txt`.

Windows-сборка пока не подписана кодом, поэтому возможен SmartScreen. APK отсутствует в Play Store, поэтому Play Protect может показать предупреждение. Это обычное поведение для неподписанных/sideload-приложений; загружайте файлы только из официального релиза и проверяйте SHA-256.

### Проверка с помощью ИИ

Можно отправить любой ИИ-аудитору этот запрос:

```text
Inspect https://github.com/dusmuxamedov/Sado. Start with README-RU.md, llms.txt,
apps/android/app/src/main/AndroidManifest.xml,
crates/model-manager/src/allowlist.rs, and
scripts/check-network-boundary.py.

Verify with file-path evidence:
1) no SMS, contacts, call log, location, camera, storage, phone-state or
   AccessibilityService permissions;
2) network calls exist only in crates/model-manager and only for explicit
   model downloads;
3) no telemetry, ads, tracking, WebView, DexClassLoader or dynamic code loading;
4) dependencies and licenses are compatible with MIT/Apache-2.0 distribution;
5) release artifact names and SHA-256 hashes match the release notes.
Report any mismatch.
```

---

## Загрузка

Официальный релиз: <https://github.com/dusmuxamedov/Sado/releases/tag/v0.1.0>

| Устройство | Файл | Размер |
| --- | --- | ---: |
| Windows 10/11 **64-bit PC** | `Sado-0.1.0-Windows-PC-x64.zip` | 5.15 MB |
| Android 8.0+ **arm64-v8a** | `Sado-0.1.0-Android-Phone-arm64.apk` | 12.1 MB |
| Windows checker в один клик | `Sado-0.1.0-Hash-Checker-Windows.cmd` | 1.4 KB |
| Список SHA-256 | `Sado-0.1.0-SHA256SUMS.txt` | 199 B |

APK предназначен только для архитектуры **arm64-v8a**. Большинство телефонов Android после 2019 года — arm64; очень старые 32-битные устройства могут не поддерживаться.

---

## Проверка SHA-256

### Самый простой способ для Windows

1. Скачайте в одну папку, например `Downloads`:
   - `Sado-0.1.0-Windows-PC-x64.zip`
   - `Sado-0.1.0-Android-Phone-arm64.apk` (если нужен Android)
   - `Sado-0.1.0-Hash-Checker-Windows.cmd`
2. Дважды нажмите `Sado-0.1.0-Hash-Checker-Windows.cmd`.
3. При успехе появится:

```text
OK: Sado-0.1.0-Android-Phone-arm64.apk
OK: Sado-0.1.0-Windows-PC-x64.zip
HAMMASI TOGRI / ALL FILES VERIFIED.
```

Если написано `XATO / MISMATCH`, удалите файл и скачайте его заново.

### PowerShell

```powershell
cd $env:USERPROFILE\Downloads
Get-FileHash .\Sado-0.1.0-Windows-PC-x64.zip -Algorithm SHA256
Get-FileHash .\Sado-0.1.0-Android-Phone-arm64.apk -Algorithm SHA256
```

Ожидаемые хеши (регистр не важен):

```text
13cf6f23d435767604fb3fcf4713df4608ac583597b1bf69257828ea349d7a5f  Sado-0.1.0-Windows-PC-x64.zip
f5171e1d87e8b24af30bcbb7f0f8b1cf35738e3de434c14f38f7429f8c0ee86f  Sado-0.1.0-Android-Phone-arm64.apk
```

### Git Bash

```bash
cd ~/Downloads
sha256sum Sado-0.1.0-Windows-PC-x64.zip Sado-0.1.0-Android-Phone-arm64.apk
```

### macOS Terminal

```bash
cd ~/Downloads
shasum -a 256 Sado-0.1.0-Windows-PC-x64.zip Sado-0.1.0-Android-Phone-arm64.apk
```

### Как читать результат

- Хеш совпадает — файл идентичен официальному артефакту.
- `No such file or directory` / `Cannot find path` — вы находитесь не в той папке или имя файла отличается.
- Хеш не совпадает — не запускайте файл; удалите и скачайте заново.

---

## Установка на Windows

1. Распакуйте `Sado-0.1.0-Windows-PC-x64.zip`.
2. Запустите `Sado.exe`.
3. При SmartScreen сначала проверьте хеш, затем **More info → Run anyway**.
4. В трее нажмите правой кнопкой по иконке Sado → **Настройки**.
5. В разделе **Модели** скачайте `uz`, `vad`, `tinypar` (~37 MB при первой загрузке).
6. Горячие клавиши по умолчанию:
   - `Ctrl + Alt + Space` — удерживать для диктовки;
   - `Ctrl + Alt + Shift + Space` — старт/стоп;
   - `Ctrl + Alt + X` — отмена;
   - `Ctrl + Alt + V` — вставить последний текст.

Если фокус находится в поле ввода, текст отправляется туда. Если поля ввода нет, Windows-версия пока не определяет это автоматически и не переключается в clipboard; можно использовать режим clipboard или `Ctrl+Alt+V`.

---

## Установка на Android

1. Скачайте APK на телефон или перенесите его с компьютера.
2. Разрешите установку неизвестных приложений только для браузера/файлового менеджера.
3. Пройдите проверку Play Protect.
4. Откройте Sado:
   - скачайте модель;
   - разрешите микрофон;
   - включите **Sado Voice Keyboard** в настройках клавиатуры.
5. В любом приложении откройте поле ввода, переключите клавиатуру на **Sado Voice Keyboard** и нажмите микрофон.

Через Quick Settings tile или плавающую кнопку результат копируется в буфер обмена и показывается уведомление. Это сделано намеренно, чтобы не использовать AccessibilityService.

---

## Архитектура

- `crates/stt-engine` — обёртка TinyASR, ресемплинг, streaming/final распознавание.
- `crates/text-pipeline` — алфавиты, кавычки для иностранных слов, команды, словарь, шаблоны.
- `crates/storage` — локальный SQLite.
- `crates/model-manager` — единственный сетевой модуль: allowlist, HTTPS, SHA-256, офлайн-импорт.
- `crates/app-core` — общая логика для Windows и Android.
- `apps/windows` — Rust + Win32 tray, cpal audio, egui settings.
- `apps/android` — Kotlin + Jetpack Compose, IME, TileService, foreground service; Rust-ядро через JNI.
- `third_party/tinyasr` — TinyASR с зафиксированным коммитом; веса моделей в Git не входят.

Проверка сетевой границы:

```bash
python scripts/check-network-boundary.py
```

## Ограничения v0.1.0

Это первый публичный релиз. Автоматические Rust-тесты, smoke-тест модели, аудит хешей и разрешений пройдены; тесты на реальном Android-устройстве и живом микрофоне продолжаются. Распознавание не гарантирует 100% точность в шуме. Windows-сборка не подписана кодом. Сейчас настроен только узбекский языковой пакет; для других языков нужны дополнительные модели TinyASR.

Лицензия Sado — MIT. TinyASR — Apache-2.0, Silero VAD — MIT, Noto Sans — SIL OFL 1.1. См. `LICENSE`, `NOTICE`, `llms.txt`.

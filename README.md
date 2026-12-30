# Sado

**O'zbekcha nutqni matnga aylantirish — 100% oflayn, 0 telemetriya, ochiq manba (MIT).**

Sado — Windows (x64) va Android (arm64-v8a) uchun yengil, to'liq oflayn nutqni matnga
aylantirish ilovasi. U [TinyASR](https://github.com/dkaraush/tinyasr) (Apache-2.0) rus tilidagi
kutubxonasi va o'zbek tili modeli (`uz.tzf.gz`) ustiga qurilgan. Model yuklab olingach,
internet umuman kerak emas: nutq faqat qurilmaning o'zida taniladi.

- Repo: `github.com/dusmuxamedov/Sado`
- Versiya: `0.1.0`
- Litsenziya: MIT (kod), TinyASR Apache-2.0, Silero VAD MIT (qarang: `NOTICE`, `THIRD_PARTY_NOTICES.md`)
- Holat: Play Market'da yo'q — Android faqat APK (APK sideload) tarqatiladi. GitHub Actions
  o'chirilgan (loyiha egasining talabiga ko'ra); relizlar lokal qurilib, SHA-256 bilan tekshiriladi.

## Nima qiladi

- **Faqat o'zbek tili** STT: yangi o'zbek lotin alifbosi (2026: `Ö Ğ Ş Ç`), eski lotin (1995:
  `oʻ gʻ sh ch`) va kirill yozuvini alohida tanlash.
- **Aralash nutq**: o'zbekcha gap ichidagi ruscha/inglizcha so'zlar o'z alifbosida va `"..."`
  ichida chiqadi (masalan `"вообще"`, `"короче"`, `"deadline"`). Lug'at, snippet va ovozli
  buyruqlar (`yangi qator`, `abzas`, `o'chirib tashla`, rus/ingliz ekvivalentlari) mavjud.
- **Windows**: tray agent, global hotkey'lar (hold/toggle/cancel/paste-last), suzuvchi
  pill (jonli matn + to'lqin indikatori), `SendInput` + clipboard zaxira, on-demand egui
  sozlamalar/tarix/lug'at oynasi. Idle rejimda model xotiradan bo'shatiladi.
- **Android**: **Sado Ovozli klaviatura** (InputMethodService — istalgan matn maydoniga
  to'g'ridan-to'g'ri kiritadi), **Quick Settings tile** va ixtiyoriy **suzuvchi tugma**
  (overlay). Tile/bubble natijani clipboardga nusxalaydi va bildirishnoma chiqaradi
  (AccessibilityService ishlatilmaydi).
- **Interfeys tillari**: o'zbekcha (default), ruscha, inglizcha.
- **Maxfiylik**: telemetriya yo'q, akkaunt yo'q, reklama yo'q, bulutli sinxronizatsiya yo'q.
  Tarix sukut bo'yicha o'chirilgan. Audio fayllar saqlanmaydi.

## Nima qilmaydi (halol cheklovlar)

- Nutq 100% xatosiz emas: TinyASR o'zbek lotin modeli upstream benchmark'da Common Voice 17
  bo'yicha ~6.6% WER, FLEURS bo'yicha ~10.1% WER ko'rsatadi; shovqinli nutq, atamalar va
  juda uzun gaplarda xatolar bo'lishi mumkin.
- Android 14+ da Quick Settings tile birinchi bosilganda qisqa transparent Activity ochiladi
  (foreground-service qoidasi tufayli); tile/bubble natijani avtomatik kiritmaydi — clipboardga
  nusxalaydi. To'g'ridan-to'g'ri kiritish faqat ovozli klaviatura (IME) orqali.
- Ovozli klaviatura — faqat mikrofon paneli (to'liq QWERTY emas); u alohida klaviatura sifatida
  tanlanadi, "Klaviatura" tugmasi orqali boshqasiga qaytiladi.
- Windows binarlari dastlab **imzosiz** (kod imzolash sertifikati yo'q), shuning uchun
  SmartScreen ogohlantirishi mumkin. Android APK Play Protect ogohlantirishi mumkin (Play Store'dan
  tashqari har qanday APK kabi). O'chirish emas, SHA-256 va manbani tekshirish tavsiya etiladi.
- `tinylid` (tilni aniqlash) va boshqa 74 til qo'shilmagan: ilova faqat o'zbek tili uchun.

## Model manbasi va tekshirish

Model fayllari Git repoga **commit qilinmaydi**. Ilova ularni faqat siz tugmani bosganda
yuklaydi yoki oflayn import qiladi, so'ng SHA-256 ni tekshiradi:

| Fayl | Hajm | SHA-256 | Manba |
| --- | --- | --- | --- |
| `uz.tzf.gz` | 34,192,850 B | `525696fb30a35ca5adb5615faec55553f451b9c2aa5401b33fa15bec2ae833b6` | tinyasr@`c2e03f2…` / HF `TelegramMessenger/TinyASR@0b8ad96…` |
| `silero_vad.onnx.gz` | 1,936,861 B | `4f4fd094f7d05a852d037c5c190c91fd2c0b87047f4f788da63ad7322e7fbc13` | tinyasr@`c2e03f2…` |
| `tinypar.tpar.gz` | 714,848 B | `e8b35212b43fd673de7fd86ced813fe44a2b126132a52b1c394d227e04917f4c` | tinyasr@`c2e03f2…` |

Tarmoq faqat `crates/model-manager` ichida; ruxsat etilgan hostlar:
`raw.githubusercontent.com`, `huggingface.co` va Hugging Face CDN hostlari (ro'yxat
`crates/model-manager/src/allowlist.rs` da). Boshqa hech qaysi Rust crate, Kotlin fayli yoki
Windows qatlami tarmoqqa chiqmaydi — `scripts/check-network-boundary.py` buni tekshiradi.

Muhim: crates.io'dagi `tinyasr 0.1.0` (2026-12-16) eski **GPL-3.0-or-later** litsenziyasida;
u ishlatilmaydi. Biz `dkaraush/tinyasr` @ `c2e03f26442ab2e4b9e14c3919a85eede2f86d84`
commitdan Apache-2.0 versiyani `third_party/tinyasr/` ga vendor qilganmiz (modellarsiz).

## Windows'da ishlatish

1. `sado.exe` ni ishga tushiring — tray ikonkasi paydo bo'ladi.
2. Avval tray menyusi → **Sozlamalar** → **Till va modellar** bo'limida `uz`, `vad`, `tinypar`
   modellarini yuklab oling (yoki oflayn `.gz` import qiling).
3. Usutun kalitlar (Sozlamalarda o'zgartiriladi):
   - `Ctrl+Alt+Space` — ushlab turganda yozish (default hold-to-talk)
   - `Ctrl+Alt+Shift+Space` — boshlash/to'xtatish
   - `Ctrl+Alt+X` — bekor qilish
   - `Ctrl+Alt+V` — oxirgi matnni qayta qo'yish
   (Global `Esc` ataylab ishlatilmadi — u boshqa ilovalarni buzadi.)
4. Chiqish yaqinlashtirilgach, birinchi marta model yuklanadi; so'ngra 5 daqiqa
   foydalanilmasa xotiradan bo'shatiladi (sozlamada o'zgartiriladi).
5. Sozlamalar/Harix/Lug'at alohida on-demand process'da ochiladi; tray process idle'da
   egui/GPU yuklamaydi.

## Android'da ishlatish (APK)

1. GitHub Releases'dan `Sado-0.1.0-android-arm64-v8a.apk` ni yuklab oling (faqat arm64
   qurilmalar; Android 8.0+).
2. O'rnatishdan oldin SHA-256 ni tekshiring (`scripts/verify-sha256.ps1` yoki `.sh`).
   Release APK sertifikatining SHA-256 fingerprint'i:
   `8F:D0:E2:B9:7B:00:2D:7F:16:CB:8C:FD:66:EE:46:60:AA:C3:94:EF:C7:E2:B9:15:A9:46:1F:C3:F9:10:A0:33`
   (`apksigner verify --print-certs <apk>` chiqishi bilan solishtiring).
3. Sado'ni ochib, **Asosiy** bo'limida:
   1. modelni yuklab oling;
   2. **Ovozli klaviaturani yoqish** (Sozlamalar → Klaviaturalar);
   3. ixtiyoriy: **Tez tayl** qo'shish va **Suzuvchi tugma**ni yoqish;
   4. mikrofon ruxsatini bering.
4. Istalgan ilovada matn maydonini bosib, klaviatura almashtirish tugmasi orqali
   **Sado Ovozli klaviatura**ni tanlang va mikrofonni bosing.
5. Tez tayl: bir marta bosing — yozish boshlanadi; ikkinchi marta bosing (yoki bildirishnomadagi
   "To'xtatish") — to'xtaydi; natija clipboardga nusxalanadi.

Batafsil ogohlantirishlar (Play Protect / SmartScreen) va ularni xavfsiz tekshirish:
[`docs/INSTALL_TRUST_GUIDE.md`](docs/INSTALL_TRUST_GUIDE.md).

## O'lchovlar (v0.1.0, shu kompyuter: i3-1215U, 7.7 GB RAM, Windows 11 Pro)

| Ko'rsatkich | O'lchangan natija |
| --- | --- |
| Windows tray idle (model yuklanmagan) | 12.4–20.7 MB Working Set (ikki o'lchov) |
| Tray warm start (tayyor holatgacha) | 54–65 ms (Python `subprocess` bilan); rebuilddan keyingi birinchi ishga tushish ~1.4–1.5 s (Windows Defender skaneri ehtimoli) |
| Idle CPU (6 s kuzatuv) | 0.000 s CPU vaqti (bir yadro ~0.000%) |
| Model yuklangan alohida `stt-engine` processi (4 thread) | 59.3 MB Working Set; yuklanish ~0.41 s (release, issiq fayl keshi) |
| Sozlamalar oynasi (egui, alohida on-demand process) | ~98 MB Working Set |
| 1 s sukunat final pass | 75 ms, 0 so'z |
| Rust workspace testlari | `cargo test --workspace` — barcha testlar o'tdi; clippy `-D warnings` o'tdi |
| Real model smoke testi | release processda yuklanish ~0.41 s, debug smoke testda 2.8 s; `uz-Latin-Russian` tanlandi |

Android real qurilmadagi tezlik/xotira o'lchovlari hali o'tkazilmagan (loyiha egasi tomonidan
telefonda tekshiriladi); bu yerda raqamlar to'qib chiqarilmaydi — faqat o'lchangan qiymatlar
keltiriladi. Windows cold-start va idle CPU qiymatlari `docs/RELEASE_NOTES_v0.1.0.md` da
yangilanadi.

## Repo tuzilmasi

```text
crates/stt-engine/       TinyASR Rust API wrapper, streaming Session + final Transcription, resampler
crates/model-manager/    ONLY network crate: allowlist, HTTPS download, SHA-256 verify, offline import
crates/text-pipeline/    Pure logic: Uzbek scripts (2026/1995/Cyrillic), foreign-word quoting, commands, dictionary, snippets
crates/storage/          SQLite (rusqlite bundled): settings, dictionary, snippets, opt-in history
crates/app-core/         Facade shared by Windows and Android shells
apps/windows/            Rust Win32 tray + cpal audio + hotkeys + pill + on-demand egui settings
apps/android/            Kotlin + Jetpack Compose app, IME, Quick Settings tile, bubble; rust-bridge JNI
third_party/tinyasr/     Vendored TinyASR source at pinned commit (no models)
packages/i18n/           uz.json, ru.json, en.json (shared source of truth)
scripts/                 network-boundary audit, SHA-256 verification, local checks, build helpers
docs/                    trust guide, architecture, privacy, building
```

## Hujjatlar

- [Maxfiylik](docs/PRIVACY.md) — qanday ma'lumot saqlanadi, qayerda, qanday o'chiriladi
- [Arxitektura](docs/ARCHITECTURE.md) — crate'lar, oqim, tarmoq chegarasi, xotira siyosati
- [Reliz yozuvlari v0.1.0](docs/RELEASE_NOTES_v0.1.0.md) — artefakt hash'lari, cert fingerprint, o'lchovlar
- [O'rnatish va ishonch](docs/INSTALL_TRUST_GUIDE.md) — UZ/RU/EN, SmartScreen/Play Protect
- [Qurish](docs/BUILDING.md) — Windows/Android build, signing, reliz skriptlari
- [Audit qo'llanmasi](AUDIT_GUIDE.md) — qator-baqator tekshiruv va AI audit prompti
- [Xavfsizlik](SECURITY.md) — zaifliklar, ta'minot zanjiri, threat model
- [llms.txt](llms.txt) — AI auditorlar uchun mashina o'qiy oladigan xarita
- [Uchinchi tomon](THIRD_PARTY_NOTICES.md) — litsenziyalar va model attribution

## Litsenziya

Original kod: **MIT** (`LICENSE`). TinyASR va uning modellari: **Apache-2.0**; Silero VAD: **MIT**;
Noto Sans shrifti: **SIL OFL 1.1**. Sado mustaqil ochiq manbali loyiha; Telegram yoki TinyASR
rasmiy ilovasi emas.

---

### Русский (кратко)

Sado — офлайн-диктовка на узбекском языке для Windows (x64) и Android (arm64-v8a) на базе
TinyASR. Три варианта письма: новый латинский (2026: Ö Ğ Ş Ç), старый латинский (oʻ gʻ sh ch)
и кириллица. Русские/английские слова в узбекской речи выводятся в своей письменности в `"..."`.
Интерфейс: узбекский (по умолчанию), русский, английский. Без телеметрии, без аккаунтов;
история выключена по умолчанию. Сеть — только в `crates/model-manager` после нажатия
«Скачать» (SHA-256 проверяется). APK распространяется только вне Play Store;
подробности и безопасная проверка — в `docs/INSTALL_TRUST_GUIDE.md`.

### English (short)

Sado is an offline Uzbek speech-to-text app for Windows (x64) and Android (arm64-v8a) built on
TinyASR. It supports the new 2026 Uzbek Latin alphabet (Ö Ğ Ş Ç), the old 1995 Latin alphabet
(oʻ gʻ sh ch) and Cyrillic. Mixed Russian/English words appear in their own script inside
`"..."`. UI languages: Uzbek (default), Russian, English. Zero telemetry, no accounts, no ads;
history is off by default. Network I/O exists only in `crates/model-manager` and happens only
after an explicit model download click, with pinned SHA-256 verification. APK is sideload-only
(no Play Store); see `docs/INSTALL_TRUST_GUIDE.md` for safe verification.

# Sado — Windows va Android uchun offline ovozli klaviatura

[Oʻzbek](README.md) · [Русский](README-RU.md) · [English](README-EN.md)

**Sado — oʻzbekcha nutqni matnga aylantiradigan, 100% oflayn ishlaydigan, ochiq manbali va telemetriyasiz diktovka ilovasi.**

- Windows 10/11 **64-bit (x64)** kompyuter uchun tray-ilova.
- Android 8.0+ **arm64-v8a** telefonlar uchun ovozli klaviatura va APK.
- Reliz: <https://github.com/dusmuxamedov/Sado/releases/tag/v0.1.0>
- Manba kodi: <https://github.com/dusmuxamedov/Sado>

Model birinchi marta yuklab olingandan keyin internet kerak boʻlmaydi: nutq faqat sizning qurilmangizda taniladi.

---

## 1. Sado nima qiladi?

- Oʻzbek tilidagi nutqni matnga aylantiradi.
- Uchta yozuv variantini qoʻllaydi:
  - yangi 2026 lotin alifbosi: `Ö Ğ Ş Ç`;
  - eski 1995 lotin alifbosi: `oʻ gʻ sh ch`;
  - kirill alifbosi.
- Oʻzbek gapi ichidagi rus/ingliz soʻzlarini oʻz alifbosida va qoʻshtirnoq ichida chiqaradi, masalan: `"вообще"`, `"короче"`, `"deadline"`.
- Shaxsiy lugʻat, tez iboralar (snippet) va ovozli buyruqlar: `yangi qator`, `abzas`, `oʻchirib tashla` va boshqalar.
- Windows’da global tugmalar, tray menyu, suzuvchi matn paneli va avtomatik matn kiritish.
- Android’da **Sado Ovozli klaviaturasi**, Quick Settings tile va ixtiyoriy suzuvchi tugma.

Interfeys tillari: oʻzbekcha (asosiy), ruscha, inglizcha.

---

## 2. Xavfsizlik va maxfiylik

Sado yopiq “qora quti” emas — barcha asosiy kod GitHub’da ochiq.

- **Telemetriya yoʻq:** foydalanish statistikasi, analitika, reklama identifikatori yoki kuzatuv SDK’si yoʻq.
- **Akkaunt yoʻq:** roʻyxatdan oʻtish, telefon raqami yoki bulutga kirish talab qilinmaydi.
- **Audio saqlanmaydi:** mikrofon ovozi faqat diktovka vaqtida xotirada qayta ishlanadi; audio fayl qilib diskka yozilmaydi.
- **Tarix sukut boʻyicha oʻchiq:** tarixni oʻzingiz yoqsangizgina lokal SQLite bazasida saqlanadi.
- **Internet faqat model yuklash uchun:** modelni ilova ichidan oʻzingiz tugma bosib yuklaysiz yoki oflayn `.gz` faylini import qilasiz. Boshqa hech qaysi modul internetga chiqmaydi.
- **Model yaxlitligi:** har bir model fayli yuklanganda SHA-256 bilan tekshiriladi.
- **Android ruxsatlari juda kam:** faqat mikrofon, bildirishnoma, foreground service va ixtiyoriy overlay. SMS, kontakt, joylashuv, kamera, qoʻngʻiroq yoki AccessibilityService yoʻq.
- **AccessibilityService ishlatilmaydi:** Android’da matn kiritish oddiy IME klaviaturasi orqali amalga oshiriladi.
- **Litsenziya:** Sado kodi MIT; TinyASR Apache-2.0; Silero VAD MIT; Noto Sans shrifti SIL OFL 1.1. Qarang: `LICENSE`, `NOTICE`, `llms.txt`.

Windows binar fayli hozircha kod bilan imzolanmagan, shuning uchun SmartScreen ogohlantirishi mumkin. Android APK Play Store’da yoʻq, shuning uchun Play Protect “noma’lum dasturchi” ogohlantirishi mumkin. Bu har qanday imzolanmagan/sideload ilova uchun normal holat; faylni faqat rasmiy relizdan yuklang va SHA-256 ni tekshiring.

### AI orqali tekshirtirish

Agar xohlasangiz, quyidagi matnni istalgan AI audit vositasiga bering:

```text
Inspect https://github.com/dusmuxamedov/Sado. Start with README.md, llms.txt,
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

## 3. Yuklab olish

Rasmiy reliz: <https://github.com/dusmuxamedov/Sado/releases/tag/v0.1.0>

| Qurilma | Yuklab olinadigan fayl | Hajm |
| --- | --- | ---: |
| Windows 10/11 **64-bit PC** | `Sado-0.1.0-Windows-PC-x64.zip` | 5.15 MB |
| Android 8.0+ **arm64-v8a telefon** | `Sado-0.1.0-Android-Phone-arm64.apk` | 12.1 MB |
| Windows uchun bir marta bosiladigan hash-tekshiruvchi | `Sado-0.1.0-Hash-Checker-Windows.cmd` | 1.4 KB |
| Qoʻlda tekshirish uchun hash roʻyxati | `Sado-0.1.0-SHA256SUMS.txt` | 199 B |

Eslatma: Android APK faqat **arm64-v8a** arxitekturasiga ega. Koʻpchilik 2019-yildan keyingi Android telefonlari arm64; juda eski 32-bit telefonlarga oʻrnatilmasligi mumkin.

---

## 4. Yuklangan fayllarni tekshirish

### Eng oson usul — Windows’da ikki marta bosish

1. Relizdan quyidagi fayllarni bitta papkaga, masalan `Downloads`ga yuklab oling:
   - `Sado-0.1.0-Windows-PC-x64.zip`
   - `Sado-0.1.0-Android-Phone-arm64.apk` (agar Android uchun ham kerak boʻlsa)
   - `Sado-0.1.0-Hash-Checker-Windows.cmd`
2. `Sado-0.1.0-Hash-Checker-Windows.cmd` faylini ikki marta bosing.
3. Natija shunday boʻlsa, fayllar toʻgʻri:

```text
OK: Sado-0.1.0-Android-Phone-arm64.apk
OK: Sado-0.1.0-Windows-PC-x64.zip
HAMMASI TOʻGʻRI / ALL FILES VERIFIED.
```

Agar `XATO / MISMATCH` yozsa, fayl buzilgan yoki toʻliq yuklanmagan — uni oʻchirib, relizdan qayta yuklang.

### PowerShell orqali

```powershell
cd $env:USERPROFILE\Downloads
Get-FileHash .\Sado-0.1.0-Windows-PC-x64.zip -Algorithm SHA256
Get-FileHash .\Sado-0.1.0-Android-Phone-arm64.apk -Algorithm SHA256
```

Kutiladigan SHA-256 qiymatlari (katta-kichik harf farq qilmaydi):

```text
13cf6f23d435767604fb3fcf4713df4608ac583597b1bf69257828ea349d7a5f  Sado-0.1.0-Windows-PC-x64.zip
f5171e1d87e8b24af30bcbb7f0f8b1cf35738e3de434c14f38f7429f8c0ee86f  Sado-0.1.0-Android-Phone-arm64.apk
```

PowerShell `Hash` ustunida katta harflar bilan koʻrsatadi; solishtirishda farq qilmaydi.

### Git Bash orqali

```bash
cd ~/Downloads
sha256sum Sado-0.1.0-Windows-PC-x64.zip Sado-0.1.0-Android-Phone-arm64.apk
```

### macOS Terminal orqali

```bash
cd ~/Downloads
shasum -a 256 Sado-0.1.0-Windows-PC-x64.zip Sado-0.1.0-Android-Phone-arm64.apk
```

### Natijani qanday tushunish kerak?

- Hash qiymati yuqoridagi bilan bir xil boʻlsa — fayl rasmiy relizdagi fayl bilan bir xil.
- `No such file or directory` yoki `Cannot find path` — terminal notoʻgʻri papkada yoki fayl nomi boshqacha. `cd` bilan fayllar turgan papkaga oʻting.
- Hash boshqacha chiqsa — faylni ishlatmang, oʻchirib qayta yuklang.
- Hash faqat fayl yaxlitligini tekshiradi; imzo va ruxsatlarni ham koʻrib chiqish uchun `llms.txt` va `scripts/check-network-boundary.py`ga qarang.

---

## 5. Windows’da ishga tushirish

1. `Sado-0.1.0-Windows-PC-x64.zip`ni oching va papkaga chiqaring.
2. `Sado.exe`ni ishga tushiring.
3. SmartScreen oynasi chiqsa, avval hash toʻgʻri ekaniga ishonch hosil qiling, soʻng **More info → Run anyway**.
4. Tray’da Sado ikonkasi paydo boʻladi. Unga oʻng tugma bosing → **Sozlamalar**.
5. **Modellar** boʻlimida `uz`, `vad` va `tinypar` modellarini yuklab oling. Birinchi yuklash taxminan 37 MB; undan keyin ilova oflayn ishlaydi.
6. Standart tugmalar:
   - `Ctrl + Alt + Space` — ushlab turganda gapirish;
   - `Ctrl + Alt + Shift + Space` — yozishni boshlash/toʻxtatish;
   - `Ctrl + Alt + X` — bekor qilish;
   - `Ctrl + Alt + V` — oxirgi matnni qayta qoʻyish.

Agar kursor matn kiritiladigan maydonda boʻlsa, matn oʻsha joyga yuboriladi. Agar matn maydoni fokusda boʻlmasa, Windows hozircha fokusni aniqlab avtomatik clipboard’ga oʻtmaydi; clipboard rejimini yoki `Ctrl+Alt+V` ni ishlatish mumkin.

---

## 6. Android’da oʻrnatish va ishlatish

1. APK’ni telefonning oʻzidan yoki kompyuterdan koʻchirib oʻrnating.
2. Android soʻrasa, faqat brauzer/fayl menejeri uchun “nomaʼlum manbadan oʻrnatish” ruxsatini bering.
3. Play Protect tekshiruvidan oʻtkazing. “Nomaʼlum dasturchi” ogohlantirishi Play Store’dan tashqari APK uchun normal.
4. Sado’ni oching:
   - modelni yuklang;
   - mikrofon ruxsatini bering;
   - **Ovozli klaviaturani yoqish** boʻlimidan Sado klaviaturasini yoqing.
5. Istalgan ilovada matn maydonini bosing, klaviatura almashtirgichidan **Sado Voice Keyboard**’ni tanlang va mikrofon tugmasini bosing.
6. Toʻxtatganda matn toʻgʻridan-toʻgʻri matn maydoniga yoziladi.

Quick Settings tile yoki suzuvchi tugma orqali yozilgan matn esa clipboard’ga nusxalanadi va bildirishnoma chiqaradi. Bu ataylab qilingan: boshqa ilovalarga AccessibilityService orqali aralashilmaydi.

---

## 7. Texnik arxitektura qisqacha

- `crates/stt-engine` — TinyASR bilan ishlash, audio resampling, streaming/final transkripsiya.
- `crates/text-pipeline` — oʻzbek alifbolari, aralash soʻzlarni qoʻshtirnoq qilish, buyruqlar, lugʻat va snippet.
- `crates/storage` — lokal SQLite sozlamalar/lugʻat/snippet/tarix.
- `crates/model-manager` — yagona internet moduli: allowlist, HTTPS, SHA-256, oflayn import.
- `crates/app-core` — Windows va Android uchun umumiy mantiq.
- `apps/windows` — Rust + Win32 tray, cpal audio, egui sozlamalar oynasi.
- `apps/android` — Kotlin + Jetpack Compose, IME, TileService, foreground service; Rust yadro JNI orqali ulanadi.
- `third_party/tinyasr` — Apache-2.0 litsenziyali TinyASR’ning pinned versiyasi; model ogʻirliklari Git’da yoʻq.

Tarmoq chegarasini oʻzingiz tekshirish uchun:

```bash
python scripts/check-network-boundary.py
```

---

## 8. Maʼlum cheklovlar

- Bu birinchi public `v0.1.0` relizi. Avtomatik Rust testlari, model smoke testi, hash va permission audit oʻtgan; real Android qurilma va jonli mikrofon testlari hamjamiyat/egasi tomonidan davom ettiriladi.
- Nutq 100% xatosiz emas; shovqin, kuchli urgʻu va yangi atamalar xatoni oshirishi mumkin.
- Android tile/bubble matnni clipboard’ga qoʻyadi; toʻgʻridan-toʻgʻri kiritish uchun IME klaviaturasidan foydalaning.
- Windows binar fayli hozircha kod bilan imzolanmagan; SmartScreen ogohlantirishi hash tekshiruvi bilan qoplanadi.
- Hozircha faqat oʻzbek tili uchun model paketi sozlangan; TinyASR’ning boshqa tillari uchun qoʻshimcha model paketlari kerak.

## Litsenziya

Sado original kodi MIT. TinyASR Apache-2.0, Silero VAD MIT, Noto Sans SIL OFL 1.1. Batafsil: `LICENSE`, `NOTICE`, `llms.txt`.

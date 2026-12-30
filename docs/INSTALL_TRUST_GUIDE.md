# O'rnatish va ishonch qo'llanmasi / Install & Trust Guide (UZ · RU · EN)

Sado Play Store'da yo'q va Windows binarlari hozircha imzosiz. Shu sababli Android Play Protect
va Windows SmartScreen ogohlantirishi mumkin. Bu qo'llanma **hech qanday xavfsizlikni butunlay
o'chirishni talab qilmaydi**: avval faylni tekshirasiz, keyin o'rnatasiz.

## O'zbekcha

### Nega ogohlantirish chiqadi?

- **Android "File might be harmful" / "Play Protect doesn't recognize this developer"** —
  Google Play'dan tashqarida yuklangan **har qanday** APK uchun standart ogohlantirish, hatto
  u toza ochiq manbali ilova bo'lsa ham. Bu Sado'ning "virus" ekanini anglatmaydi; Play Protect
  shunchaki bu ilovani o'z bazasida ko'rmagan.
- **Windows "Windows protected your PC" (SmartScreen)** — yangi ochiq manbali `.exe` uchun
  standart ogohlantirish; sababi hozircha kod imzolash (EV) sertifikati yo'qligi.
- **Muhim**: Play Protect'ni butunlay o'chirmang, qurilmani root qilmang, "Unknown sources"ni
  doimiy yoqib qo'ymang. Faqat quyidagi tekshiruvdan keyin ruxsat bering.

### 3 qadamli xavfsiz tekshiruv

1. **Manba**: faqat rasmiy sahifadan yuklang —
   `github.com/dusmuxamedov/Sado/releases` (boshqa sayt, Telegram kanali yoki mirror emas).
2. **SHA-256**:
   - Windows PowerShell: `Get-FileHash -Algorithm SHA256 <fayl>` yoki
     `.\scripts\verify-sha256.ps1 -File <fayl>`;
   - Linux/macOS: `sh scripts/verify-sha256.sh <fayl>`;
   - `SHA256SUMS.txt` dagi hash bilan aynan mos kelishi shart. Mos kelmasa — o'rnatmang.
3. **Ruxsatlar**: Sado so'raydigan ruxsatlar faqat:
   - Mikrofon (`RECORD_AUDIO`) — faqat siz yozayotganda;
   - Internet (`INTERNET`) — faqat siz model yuklash tugmasini bosganda;
   - Foreground service (mikrofon) — yozish paytida holat ko'rsatiladi;
   - Bildirishnomalar — yozish holati;
   - Boshqa ilovalar ustida ko'rsatish (`SYSTEM_ALERT_WINDOW`) — faqat suzuvchi tugmani
     o'zingiz yoqsangiz.
   Agar biron ilova SMS, kontaktlar, joylashuv, kamera, qo'ng'iroqlar yoki bank ma'lumotlarini
   so'rasa — **to'xtating, bu Sado emas**.
   Qurilgan APK ning merged manifestida AndroidX avtomatik qo'shadigan
   `uz.dusmuxamedov.sado.DYNAMIC_RECEIVER_NOT_EXPORTED_PERMISSION` ham ko'rinadi — bu faqat
   ilova ichida ishlatiladigan signature-level self-permission, foydalanuvchi ruxsati emas.

### Android APK o'rnatish

1. APK ni yuklab, SHA-256 ni tekshiring.
2. Fayl menejerida APK ni oching; Android so'rasa, faqat o'sha fayl menejeri/brauzer uchun
   "Install unknown apps" ruxsatini yoqing (Sozlamalar → Ilovalar → Maxsus ruxsat).
3. Play Protect "Scan app" taklif qilsa — skanerlashga ruxsat bering; "Install anyway" faqat
   SHA-256 to'g'ri bo'lgandagina.
4. O'rnatgach, kerak bo'lsa "Install unknown apps" ruxsatini qayta o'chirib qo'ying.
5. Sado'ni ochib, **Asosiy** bo'limida:
   - modelni yuklab oling (yoki oflayn `.gz` import qiling);
   - **Ovozli klaviaturani yoqish** (Sozlamalar → Klaviaturalar → Sado Ovozli klaviatura);
   - ixtiyoriy: **Tez tayl** va **Suzuvchi tugma**;
   - mikrofon ruxsatini bering.
6. Istalgan ilovada matn maydonida klaviatura almashtirish tugmasini bosib
   **Sado Ovozli klaviatura**ni tanlang va mikrofon tugmasini bosing. Matn to'g'ridan-to'g'ri
   maydonga kiritiladi.
7. Tez tayl: bir marta bosish — yozish; ikkinchi marta (yoki bildirishnomadagi "To'xtatish") —
   to'xtatish. Natija clipboardga nusxalanadi va bildirishnoma chiqadi. Tile/bubble ataylab
   AccessibilityService'siz ishlaydi; shuning uchun ular matnni to'g'ridan-to'g'ri boshqa
   ilovaga yoza olmaydi. Android 14+ da tile birinchi bosilganda qisqa transparent oyna ochiladi
   (foreground-service qoidasi).
8. Suzuvchi tugma faqat siz uni yoqqaningizda overlay ruxsatini so'raydi.

### Windows o'rnatish

1. ZIP/MSI ni GitHub Releases'dan yuklab, SHA-256 ni tekshiring.
2. `sado.exe` ni ishga tushiring. SmartScreen chiqsa: **More info → Run anyway** faqat hash
   to'g'ri bo'lgandagina.
3. Tray menyusi → **Sozlamalar** → **Till va modellar** bo'limida modellarni yuklab oling.
4. Usutun kalitlar: `Ctrl+Alt+Space` (ushlab gapirish), `Ctrl+Alt+Shift+Space` (almashtirish),
   `Ctrl+Alt+X` (bekor), `Ctrl+Alt+V` (oxirgi matnni qayta qo'yish).
5. Admin huquqidagi oynalarga `SendInput` kirita olmaydi (Windows UIPI cheklovi); bunday holatda
   "clipboard orqali qo'yish" rejimini ishlating.

### Nima uchun bu xavfsiz deb ishonishingiz mumkin?

- Kod MIT litsenziyasida ochiq; UI/sozlamalar/kod to'liq GitHub'da.
- Tarmoq faqat `crates/model-manager` da; boshqa hech qanday crate yoki Kotlin fayli tarmoqqa
  chiqmaydi. Buni `python scripts/check-network-boundary.py` avtomatik tekshiradi.
- Model fayllari faqat siz bosganda yuklanadi, SHA-256 tekshiriladi; oflayn import ham bor.
- Telemetriya, reklama, akkaunt, kuzatuv va avtomatik yangilanish yo'q.
- `AndroidManifest.xml` da taqiqlangan permission'lar (SMS, kontakt, joylashuv, kamera,
  accessibility, boot) umuman yo'q.
- Batafsil: `llms.txt`, `AUDIT_GUIDE.md`, `SECURITY.md`, `docs/PRIVACY.md`.

---

## Русский (кратко)

Sado распространяется **вне Play Store** (только APK) и Windows-сборки пока **без подписи**,
поэтому Play Protect и SmartScreen могут предупреждать. Никогда не отключайте защиту насовсем
и не делайте root. Перед установкой:

1. Скачивайте только со страницы `github.com/dusmuxamedov/Sado/releases`.
2. Сверьте SHA-256 с `SHA256SUMS.txt` (`verify-sha256.ps1`/`.sh` или `Get-FileHash`).
   Хэш не совпал — не устанавливать.
3. Проверьте разрешения: только микрофон, интернет (только загрузка моделей), foreground service
   (микрофон), уведомления и опционально overlay. Если запрашиваются SMS, контакты, геолокация,
   камера, звонки — остановитесь, это не Sado.

Android: разрешите установку из неизвестных источников только файловому менеджеру/браузеру на
время установки, затем отключите. Откройте Sado → скачайте модель → включите «Sado Voice
Keyboard» в настройках клавиатур → выберите её в любом поле ввода. Плитка/плавающая кнопка
копируют результат в буфер обмена (без AccessibilityService); на Android 14+ плитка на миг
открывает прозрачную Activity из-за правил foreground service.

Windows: SmartScreen → «Подробнее» → «Выполнить в любом случае» только после совпадения
SHA-256. Модели скачиваются в «Настройки → Язык и модели». В окна с правами администратора
SendInput не работает (UIPI) — используйте режим буфера обмена.

## English (short)

Sado is **not on the Play Store** (APK sideload only) and Windows builds are currently
**unsigned**, so Play Protect / SmartScreen may warn. Never turn protections off permanently
and never root your device. Before installing:

1. Download only from `github.com/dusmuxamedov/Sado/releases`.
2. Verify SHA-256 against `SHA256SUMS.txt` (`verify-sha256.ps1` / `.sh` or `Get-FileHash`).
   If it does not match, do not install.
3. Check permissions: microphone, internet (explicit model downloads only), foreground service
   (microphone), notifications, and opt-in overlay. If an app asks for SMS, contacts, location,
   camera, or calls, stop — that is not Sado.

Android: grant "install unknown apps" only to the file manager/browser temporarily, then turn it
off. In Sado, download the model, enable "Sado Voice Keyboard" in Settings → Keyboards, then
pick it from any text field. Quick Settings tile / floating bubble copy the result to the
clipboard (no AccessibilityService); on Android 14+ the tile briefly opens a transparent
Activity because of foreground-service rules.

Windows: SmartScreen → "More info" → "Run anyway" only after the hash matches. Download models
from Settings → Language & models. `SendInput` cannot type into elevated windows (UIPI); use
clipboard insertion mode instead.

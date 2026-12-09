# PELICULA pentru telefon și tabletă · for phone and tablet

**RO.** Variantele mobile ale PELICULA: Android (telefon și tabletă) și iOS (iPhone și iPad), în aceleași 27 de limbi ca aplicația desktop. Ca la desktop: fără cont, fără cloud, fără urmărire.

| | Android | iOS / iPadOS |
|---|---|---|
| Înregistrare ecran | MediaProjection + MediaRecorder (MP4/H.264), pauză, numărătoare inversă, microfon, durată maximă | extensie ReplayKit (tot sistemul), microfon din selectorul sistemului |
| Captură de ecran | da (PNG în Pictures/PELICULA) | nu: iOS nu permite unei aplicații să captureze alte aplicații; folosește captura sistemului |
| Bibliotecă | Movies/PELICULA și Pictures/PELICULA, căutare, deschidere, partajare, ștergere cu confirmare | dosarul aplicației, căutare, redare, partajare, salvare în Poze, ștergere |
| Interfață | telefon: bară jos · tabletă ≥ 600 dp: bară laterală · ≥ 840 dp: panou dublu | iPhone: bară de file · iPad: bară laterală + detaliu |
| Limbi | 27, alegere în aplicație (yi de la dreapta la stânga) | 27, alegere în aplicație |

Limite cunoscute: pe Android sunetul intern al telefonului nu se înregistrează (doar microfonul); pe iOS extensia are nevoie de grupul de aplicații `group.tf.trom.pelicula`, deci IPA-ul nesemnat din CI trebuie re-semnat (AltStore, Sideloadly sau contul tău de dezvoltator) înainte de instalare.

**EN.** Mobile editions of PELICULA: Android (phone and tablet) and iOS (iPhone and iPad), in the same 27 languages as the desktop app. No account, no cloud, no tracking.

## Construire · Building

- Șirurile (Android `res/values-*`, iOS `*.lproj`) se generează din `crates/pelicula-core/i18n` + `mobile/i18n`: `python3 mobile/gen_strings.py`.
- Android: `cd mobile/android && ./gradlew assembleRelease` (JDK 17+, Android SDK 35). APK semnat cu cheia de depanare; pentru un magazin, semnează-l cu cheia ta.
- iOS: `brew install xcodegen && cd mobile/ios && xcodegen generate`, apoi deschide `PELICULA.xcodeproj` în Xcode 15+ și alege echipa ta de semnare.
- CI: `.github/workflows/mobile.yml` construiește APK-ul și IPA-ul nesemnat la fiecare modificare în `mobile/` și le atașează la ciorna de lansare la etichetele `v*`.

Traducerile cheilor mobile sunt asistate de IA și nerevizuite de vorbitori nativi (cel mai puțin sigure: rmy, crh, yi, rue, eo, la).

## Instalare fără magazin · Installing without a store

- **Android:** descarcă `PELICULA-*-android.apk` din artefactele rulării Mobile (sau din lansare), apoi permite „Instalare din surse necunoscute” pentru aplicația de pe care îl deschizi.
- **iOS/iPadOS:** IPA-ul din CI este nesemnat. Variante: AltStore sau SideStore (cont Apple gratuit, reîmprospătare la 7 zile), Sideloadly, sau Xcode cu contul tău (`xcodegen generate`, apoi Run pe dispozitiv). Pentru TestFlight/App Store ai nevoie de contul de dezvoltator Apple.

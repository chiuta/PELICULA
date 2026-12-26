# PELICULA

**Nagrywanie ekranu, zrzuty z adnotacjami i samodzielnie hostowane udostępnianie — w Rust, bez konta, bez chmury i bez śledzenia.**

<!-- langbar -->
[Română](README.md) · [English](README.en.md) · [Français](README.fr.md) · [Italiano](README.it.md) · [Español](README.es.md) · [Português](README.pt.md) · [Deutsch](README.de.md) · [Magyar](README.hu.md) · [Українська](README.uk.md) · [Romani čhib](README.rmy.md) · [Türkçe](README.tr.md) · [Qırımtatarca](README.crh.md) · [Русский](README.ru.md) · [Српски](README.sr.md) · [Slovenčina](README.sk.md) · [Български](README.bg.md) · [Hrvatski](README.hr.md) · [Ελληνικά](README.el.md) · [ייִדיש](README.yi.md) · [Čeština](README.cs.md) · Polski · [Հայերեն](README.hy.md) · [Русинська](README.rue.md) · [Shqip](README.sq.md) · [Македонски](README.mk.md) · [Esperanto](README.eo.md) · [Latina](README.la.md)
<!-- /langbar -->

PELICULA to napisana od zera implementacja typu „clean-room” dla kategorii
narzędzi „nagraj mój ekran i od razu wyślij link”. Kluczowa różnica: link
wskazuje na **Twój własny komputer lub serwer**, a nie na cudzą chmurę.

> Stan: `0.1.0-alpha.11`. Zweryfikowane od początku do końca w systemie Linux/X11. Ścieżki
> kodu dla Windows i macOS są napisane i przetestowane jednostkowo, ale **nie były jeszcze
> uruchamiane na prawdziwych maszynach** — zobacz [Znane ograniczenia](#znane-ograniczenia).

## Funkcje

| Funkcja | Jak robi to PELICULA |
|---|---|
| Nagrywanie jednym kliknięciem, bez limitu czasu | `pelicula record` / przycisk w GUI; maksymalny czas jest opcjonalny |
| Cały ekran, jeden monitor, obszar wybrany myszą, okno | wybór obszaru na zamrożonym obrazie; `--region`, `--monitor`, `--window` |
| Mikrofon + dźwięk komputera, zmiksowane | wybór źródeł w GUI lub przez `--mic`, `--system` |
| Sama kamera internetowa albo ekran + kamera (obraz w obrazie) | regulowany róg i rozmiar |
| Zrzuty ekranu z adnotacjami | strzałka, linia, prostokąt, elipsa, zakreślacz, pikselizacja, pióro, tekst, kroki numerowane |
| Link do udostępniania kopiowany do schowka | wbudowany serwer HTTP, losowy 128-bitowy token |
| Prywatny dostęp | hasło dla każdego linku (Argon2id), termin ważności, unieważnianie |
| Kto oglądał, kiedy i jak długo | lokalne statystyki dla każdego linku |
| Kod osadzania | `<iframe>` do strony odtwarzacza |
| Tagi i kolekcje | lokalna biblioteka z wyszukiwaniem |
| Szyfrowanie | XChaCha20-Poly1305 w blokach, z hasłem, dla plików biblioteki |
| Dyktowanie / transkrypcja | lokalne napisy `.vtt` przez plik wykonywalny whisper.cpp (opcjonalnie) |
| Windows, macOS, Linux; 27 języków | ro, en, fr, it, es, pt, de, hu + 19 języków dodanych w alpha.5 (zobacz niżej) |

### Poza podstawami

Pauza/wznowienie · bufor powtórek („zapisz ostatnie N sekund”) · transmisja na żywo RTMP
na własny serwer · zoptymalizowany eksport GIF · bezstratne przycinanie · konwersja
MP4/WebM/MKV · wyodrębnianie dźwięku · zmiana prędkości · odliczanie · sprzętowe kodery
z automatycznym przełączaniem na zapasowe · nagrywanie samego dźwięku · wysyłanie na własny
WebDAV lub dowolny punkt końcowy HTTP · sterowanie z innego procesu (`pelicula stop|pause|resume|toggle|cancel`,
można przypisać do skrótów systemowych) · pośredni plik Matroska odporny na awarie ·
tryb przenośny (folder `Data/` obok pliku wykonywalnego).

Nowości w alpha.2: 16 łączonych **efektów kamery** · dowolny **plik wideo, obraz lub
strumień sieciowy jako kamera** · okrągła ramka kamery · **zdjęcia z kamery** ·
**kamera sieciowa** (na żywo MJPEG przez HTTP dla przeglądarek i VLC) · **kamera wirtualna**
w systemie Linux przez v4l2loopback · transmisja na **kilka adresów RTMP** jednocześnie ·
**odzyskiwanie po awarii** (`pelicula recover`) · przycinanie z dokładnością do klatki.

Nowości w alpha.3: **skróty globalne** (Ctrl+Alt+F8/F9/F10) · redukcja szumu
mikrofonu, **osobne ścieżki audio**, pliki jako źródła dźwięku · rozmywanie obszaru,
znak wodny, **wypalone napisy**, oczyszczanie dźwięku, umieszczanie na tle, łączenie
klipów, APNG/WebP · nieprzezroczyste **zasłanianie** i narzędzie reflektora · **kody QR**,
linki z limitem wyświetleń, prędkość odtwarzania i zlokalizowana strona odtwarzacza ·
prywatne pliki wynikowe (0600), zabezpieczenie przed pełnym dyskiem, zaplanowany start,
kamera z zielonym tłem.

Nowości w alpha.4: wbudowany **HTTPS** do udostępniania (`serve --tls`) · **sceny**
(ekran, kilka kamer, obrazy i tekst na płótnie) · **wyróżnianie kliknięć i skrótów** ·
zrzuty z przewijaniem · **OCR** przez tesseract · wizualny **edytor przycinania** ·
**silnik natywny**, który w systemie Linux nie wymaga FFmpeg (tylko obraz) · skrypty
pakowania AppImage / w formacie PortableApps / DMG · nieprzetestowana ścieżka portalu
Wayland i przechwytywanie dźwięku systemowego WASAPI w Windows. Cały obszar roboczy
przechodzi teraz sprawdzanie typów dla Windows i macOS, ale nadal nigdy tam nie był uruchamiany.

### Nowość w alpha.6: przewodniki i dowody

Nagraj procedurę raz. PELICULA zamieni ją w przewodnik krok po kroku, quiz, interaktywne demo lub pakiet SCORM i będzie go aktualizować — wszystko na Twoim komputerze.

- **Przewodniki, quizy i interaktywne dema.** Kroki z Twoich kliknięć i klawiszy, opisane tekstem z ekranu; przewodnik HTML, quiz, demo „kliknij właściwe miejsce”, pakiet SCORM, historia wersji, kontrole dostępności i audiodeskrypcja.
- **Dowód, że nagranie jest Twoje.** Podpisane pochodzenie, zapieczętowany łańcuch bloków, kotwica czasu, kilka podpisów różnych osób, odcisk percepcyjny rozpoznający ponownie zakodowaną kopię oraz manifest C2PA dla c2patool. PELICULA sama nie podpisuje C2PA.
- **Przewodnik na żywo i lokalny dostęp dla AI.** Coach czyta Twój prawdziwy ekran i mówi, na którym jesteś kroku; lokalny serwer MCP tylko do odczytu pozwala asystentowi AI czytać Twoje przewodniki bez wynoszenia ich z komputera.

📖 Dokumentacja: [GUIDES.pl.md](docs/GUIDES.pl.md)

🔒 Wersja 0.1.0-alpha.8 powstała po antagonistycznym audycie bezpieczeństwa: ścisła weryfikacja podpisów przy współpodpisach, nowa sól klucza przy każdym transferze z biletem, limity na przekaźniku, ochrona przed zgadywaniem hasła dla udostępnianych linków oraz pełniejsze maskowanie numerów IBAN i haseł.

⬇️ [Pobierz PELICULA](https://github.com/chiuta/PELICULA/releases/latest) · Linux · Windows · macOS · Android

🔎 **Nowa wersja:** `pelicula check-update` albo przycisk „Sprawdź nową wersję” w sekcji Ustawienia. Z `api.github.com` (który widzi twój adres IP) program łączy się tylko na twoje życzenie, nigdy przy starcie; niczego nie pobiera ani nie instaluje. W telefonie przycisk tylko otwiera stronę wydań w przeglądarce.

### Języki (alpha.5)

Interfejs, ten README i strona prezentacyjna są dostępne w 27 językach:
ro, en, fr, it, es, pt, de, hu oraz — dodane w alpha.5 — języki mniejszości
narodowych Rumunii: uk, rmy, tr, crh, ru, sr (cyrylica), sk, bg,
hr, el, yi (od prawej do lewej), cs, pl, hy, rue, sq, mk — a także esperanto (eo) i
łacina (la). GUI zawiera czcionkę DejaVu Sans, aby język ormiański i jidysz
wyświetlały się w każdym systemie.

## Instalacja

[FFmpeg](https://ffmpeg.org) musi znajdować się w `PATH`, obok pliku wykonywalnego lub być wskazany w Ustawieniach.

```bash
git clone https://github.com/chiuta/PELICULA && cd PELICULA
cargo build --release
pelicula doctor
```

## Szybki start

```bash
pelicula record                                   # cały ekran do Ctrl+C
pelicula record --region 100,50,1280x720 --mic default --system default
pelicula record --mode screen-cam --duration 60 --share
pelicula shot --delay 3
pelicula share a1b2 --hours 48 --password secret && pelicula serve
pelicula links
```

Skróty w GUI: **F9** start/stop, **F10** pauza, **F8** zrzut ekranu.

Linki obsługuje sama PELICULA w sieci lokalnej (domyślnie port 7878).
Aby udostępnić je w internecie, umieść przed nią własne odwrotne proxy HTTPS lub tunel;
hasła do linków są przesyłane jako uwierzytelnianie Basic, więc **poza siecią LAN używaj HTTPS**.

## Znane ograniczenia

- **Windows i macOS nie były testowane na prawdziwym sprzęcie.** Ich polecenia przechwytywania są generowane i testowane jednostkowo, a CI buduje wszystkie trzy systemy, ale pierwsze prawdziwe uruchomienie należy do Ciebie; zgłoszenia są mile widziane.
- **Wayland**: zwykłe przechwytywanie używa X11. Istnieje ścieżka przez portal systemowy (`pelicula record --wayland`, tylko w kompilacjach z `--features wayland`, wymaga GStreamer), ale **nigdy nie została uruchomiona**; do czasu potwierdzenia używaj sesji Xorg.
- **Dźwięk komputera** działa od razu w systemie Linux; Windows wymaga „Stereo Mix” lub wirtualnego kabla audio, macOS urządzenia pętli zwrotnej, takiego jak BlackHole.
- **Prawdziwych kamer internetowych, mikrofonu, dźwięku systemowego, kamery wirtualnej i transkrypcji** nie dało się sprawdzić w środowisku budowania (brak urządzeń). Efekty i obraz w obrazie zweryfikowano z plikiem użytym jako kamera, RTMP z lokalnym serwerem.
- Skróty globalne GUI są rejestrowane w systemie, ale ich działania nie dało się zweryfikować w środowisku budowania; jako rozwiązanie zapasowe przypisz `pelicula toggle` i `pelicula stop` w ustawieniach pulpitu.
- Pełna lista znanych problemów znajduje się w [AUDIT.md](AUDIT.md) (po rumuńsku).
- Tłumaczenia (interfejs, README, strona prezentacyjna) na wszystkie języki poza rumuńskim i angielskim powstały z pomocą AI i **nie zostały sprawdzone przez rodzimych użytkowników**; najmniej pewne: rmy, crh, yi, rue, eo, la. Poprawki są mile widziane.

## Licencja i pochodzenie

[Apache-2.0](LICENSE). Zasady pochodzenia opisano w [CLEANROOM.md](CLEANROOM.md),
a komponenty stron trzecich w [NOTICE](NOTICE). Nazwy produktów innych firm
są znakami towarowymi ich właścicieli i występują wyłącznie w celach porównawczych.

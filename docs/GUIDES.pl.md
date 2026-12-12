# Przewodniki, dowody i prowadzenie na żywo (alpha.6)

<!-- langbar -->
[Română](GHIDURI.md) · [English](GUIDES.en.md) · [Français](GUIDES.fr.md) · [Italiano](GUIDES.it.md) · [Español](GUIDES.es.md) · [Português](GUIDES.pt.md) · [Deutsch](GUIDES.de.md) · [Magyar](GUIDES.hu.md) · [Українська](GUIDES.uk.md) · [Romani čhib](GUIDES.rmy.md) · [Türkçe](GUIDES.tr.md) · [Qırımtatarca](GUIDES.crh.md) · [Русский](GUIDES.ru.md) · [Српски](GUIDES.sr.md) · [Slovenčina](GUIDES.sk.md) · [Български](GUIDES.bg.md) · [Hrvatski](GUIDES.hr.md) · [Ελληνικά](GUIDES.el.md) · [ייִדיש](GUIDES.yi.md) · [Čeština](GUIDES.cs.md) · Polski · [Հայերեն](GUIDES.hy.md) · [Русинська](GUIDES.rue.md) · [Shqip](GUIDES.sq.md) · [Македонски](GUIDES.mk.md) · [Esperanto](GUIDES.eo.md) · [Latina](GUIDES.la.md)
<!-- /langbar -->

Wszystko poniżej działa na Twoim własnym komputerze; nic nie jest nigdzie wysyłane. Nagrywaj z zapisem kliknięć i klawiszy, a potem użyj poniższych poleceń na nagraniu (`a1b2` to identyfikator w bibliotece lub ścieżka klipu).

```bash
pelicula record --clicks --keys --duration 60
```

## Przewodniki

| Polecenie | Co robi |
|---|---|
| `guide a1b2` | przewodnik krok po kroku (HTML lub `--markdown`), opisany tekstem z ekranu; znalezione dane wrażliwe są zasłaniane |
| `guide-quiz a1b2` | quiz „co następuje po kroku X?”, wynik lokalny, bez modelu językowego |
| `guide-hotspot a1b2` | interaktywne demo: czytelnik klika właściwe miejsce na obrazie; błędy są liczone |
| `guide-scorm a1b2` | pakiet SCORM 1.2 (ZIP) z przewodnikiem i quizem; nie wypróbowany z prawdziwym LMS |
| `guide-track a1b2` + `heatmap f1.json f2.json` | przewodnik, który lokalnie zapisuje, dokąd doszedł czytelnik; pliki postępu łączy `heatmap` |
| `guide-branch a1 a2` | przewodnik z rozgałęzieniami z kilku nagrań tego samego procesu |
| `guide-versions snapshot\|history\|show\|publish\|diff a1b2` | historia wersji powiązana skrótami; zmodyfikowana stara wersja jest wykrywana |
| `guide-policy a1b2 rules.txt` | reguły `interzis:`, `obligatoriu:`, `maxim-pasi:`, `ordine: A < B`; kod wyjścia różny od zera przy naruszeniach |
| `guide-access guide.html` | sprawdza język, tytuł, h1, viewport i tekst alternatywny; nie sprawdza kontrastu kolorów |
| `guide --check [--replay] [--raport r.json]` | sprawdza przewodnik na żywym ekranie X11 i zapisuje raport |
| `guide-heal old new [--raport r.json]` | zastępuje zepsute kroki krokami z nowego nagrania |
| `audio-description a1b2` | tekst (i głos, jeśli istnieje lokalny silnik) mówiący, co dzieje się w każdym kroku |
| `coach a1b2 --display :0` | prowadzenie na żywo: czyta ekran i mówi, na którym kroku jesteś; nie rusza myszą |

### Wymowa

`--pronuntie plik.txt` (lub `pronuntie.txt` w folderze danych) stosuje słownik przed głosem w narracji, dubbingu i audiodeskrypcji. Jedna reguła w wierszu, `termin = wymowa`, tylko całe słowa:

```text
CNRED = see en ar ee dee
```

## Dowody

| Polecenie | Co dowodzi |
|---|---|
| `sign` / `verify` | lokalny podpis Ed25519 na odcisku SHA-256 (to nie C2PA) |
| `seal` / `verify-chain` | podpisany łańcuch bloków; usunięty lub przesunięty blok widać wraz z jego pozycją |
| `anchor` / `verify-anchor` | kotwica czasu RFC 3161 u zewnętrznego organu (wysyłane jest 32 bajty) |
| `cosign-key`, `cosign --key k --name Ana`, `verify-cosign --prag 2` | zatwierdzenie przez kilka osób, każda własnym kluczem |
| `fingerprint` + `match-copy original copy` | odcisk percepcyjny rozpoznający ponownie zakodowaną lub pomniejszoną kopię |
| `c2pa-manifest a1b2 [--cert c.pem --cheie k.pem]` | zapisuje definicję C2PA i uruchamia `c2patool`, jeśli jest zainstalowany |
| `marker` | zamraża ekran i pozwala po nim rysować (pióro, zakreślacz, kształty, ptaszek, tekst, gumka, lupa, powiększenie; zapis, schowek, drukowanie) |
| `marker-render in.png note.json out.png` | nakłada adnotacje z pliku JSON na obraz, bez interfejsu |

**Ograniczenia.** Odcisk nie potrafi rozstrzygać na prawie pustych ekranach lub z małą ilością tekstu: w pomiarach dwa różne przewodniki miały odciski różniące się o 2 bity z 256, więc takie klatki nie są liczone, a polecenie mówi, że nie może rozstrzygnąć. Wynik „kopia” jest wskazówką, nie dowodem. `c2pa-manifest` sama nie podpisuje i nie była wypróbowana z `c2patool`. Współpodpis dowodzi, że ten plik podpisały te same klucze, nie tego, kto stoi za kluczem.

## Dostęp dla asystenta AI

```bash
pelicula mcp --dir ~/PELICULA
```

Lokalny serwer MCP tylko do odczytu przez stdin/stdout z narzędziami `list_guides`, `get_guide` i `check_policy`. Żądana nazwa musi być plikiem `*.ghid*.html` bezpośrednio w podanym folderze. Tekst kroków pochodzi z Twoich plików i klient musi go traktować jako dane, nie jako instrukcje. Sprawdzono go ręcznie napisanymi komunikatami JSON-RPC, a nie prawdziwym klientem MCP.

# Cum contribui

Mulțumim! PELICULA este un proiect liber (Apache-2.0), parte din familia de aplicații de pe chiuta.ro.

1. Citiți [CLEANROOM.md](CLEANROOM.md) — regulile de proveniență sunt obligatorii.
2. Deschideți o problemă înainte de schimbări mari.
3. Înainte de cererea de integrare:
   ```bash
   cargo fmt --all
   cargo clippy --workspace --all-targets -- -D warnings
   cargo test --workspace
   scripts/e2e.sh          # Linux, cere ffmpeg și Xvfb
   ```
4. Mesajele din interfață se adaugă în `crates/pelicula-core/src/i18n.rs`, în toate cele 8 limbi (testul eșuează dacă lipsește una).
5. Orice comandă FFmpeg nouă se construiește într-o funcție pură și primește un test pentru fiecare platformă.

## Unde e cel mai mare nevoie de ajutor

- rulare și rapoarte pe **Windows** și **macOS** (`pelicula doctor`, apoi o înregistrare);
- captură **Wayland** prin portalul PipeWire;
- sunet de sistem nativ pe Windows (WASAPI loopback);
- scurtături globale native;
- revizuirea traducerilor (fr, it, es, pt, de, hu).

Prin trimiterea unei contribuții sunteți de acord ca ea să fie licențiată sub Apache-2.0.

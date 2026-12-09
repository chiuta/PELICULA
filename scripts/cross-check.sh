#!/usr/bin/env bash
# Verifică de pe Linux că tot spațiul de lucru se compilează (fără legare) pentru
# Windows și macOS. Folosește compilatorul C încrucișat din Zig (pip install ziglang)
# pentru scripturile de construcție care au nevoie de unul (biblioteca `ring`).
# Nu înlocuiește rularea pe acele sisteme: prinde doar erorile de compilare.
set -euo pipefail
python3 -m ziglang version >/dev/null 2>&1 || { echo "instalați: pip install ziglang"; exit 1; }
W="$(mktemp -d)"
trap 'rm -rf "$W"' EXIT

# Învelitoare: biblioteca `cc` trimite opțiuni pe care Zig le numește altfel.
wrap() { # nume-fișier țintă-zig
  {
    echo '#!/bin/bash'
    echo 'args=()'
    echo 'for a in "$@"; do case "$a" in --target=*|-mmacosx-version-min=*|-arch|arm64) ;; *) args+=("$a");; esac; done'
    echo "exec python3 -m ziglang cc -target $2 \"\${args[@]}\""
  } > "$W/$1"
  chmod +x "$W/$1"
}
printf '#!/bin/sh\nexec python3 -m ziglang ar "$@"\n' > "$W/ar"
chmod +x "$W/ar"
wrap win-cc x86_64-windows-gnu
wrap mac-cc aarch64-macos

rustup target add x86_64-pc-windows-gnu aarch64-apple-darwin >/dev/null
CC_x86_64_pc_windows_gnu="$W/win-cc" AR_x86_64_pc_windows_gnu="$W/ar" cargo check --workspace --target x86_64-pc-windows-gnu
CC_aarch64_apple_darwin="$W/mac-cc" AR_aarch64_apple_darwin="$W/ar" cargo check --workspace --target aarch64-apple-darwin
echo "Compilarea pentru Windows și macOS trece (doar verificare de tipuri, fără legare și fără rulare)."

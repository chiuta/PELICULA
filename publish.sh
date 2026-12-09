#!/usr/bin/env bash
# Publică depozitul pe GitHub (de rulat din Git Bash / terminal, cu `gh` autentificat).
set -euo pipefail
cd "$(dirname "$0")"
git config user.name "Alexio"
git config user.email "alexio@trom.tf"
gh repo create chiuta/PELICULA --public --source . --push \
  --description "Înregistrare de ecran, capturi adnotate și partajare auto-găzduită — clean-room, Rust, Apache-2.0"
echo "Publicat: https://github.com/chiuta/PELICULA"
echo "Pentru prima pre-lansare: git tag v0.1.0-alpha.1 && git push origin v0.1.0-alpha.1"

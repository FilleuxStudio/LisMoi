#!/usr/bin/env bash
# Compile le moteur ZONOS3 (C++/ggml de Zyphra) et le place dans src-tauri/binaries/ sous le nom attendu par Tauri.
#
#   scripts/build-engine.sh                 # détection automatique : Metal sur Mac, Vulkan si présent, sinon CPU
#   scripts/build-engine.sh --backend cpu   # build processeur seul
#   scripts/build-engine.sh --backend vulkan --cpu-fallback   # build Vulkan + build CPU de secours
#
# Prérequis : git, cmake (>= 3.21), un compilateur C++17, Rust (le normaliseur de texte est en Rust),
# et pour Vulkan le SDK Vulkan (glslc).
#
# Compatible avec le Bash 3.2 livré avec macOS : pas de `set -u`, pas d'expansion de tableau vide.
set -eo pipefail

die() { echo "ERREUR : $*" >&2; exit 1; }
need() { command -v "$1" >/dev/null 2>&1 || die "$1 est introuvable. $2"; }
need git "Installez les outils Xcode : xcode-select --install"
need cmake "Installez CMake (macOS : brew install cmake)"
need cargo "Installez Rust : https://rustup.rs"
need rustc "Installez Rust : https://rustup.rs"

# Version figée du moteur : doit correspondre aux fichiers GGUF (HF_REVISION dans core/src/models.rs).
ENGINE_REPO="${ENGINE_REPO:-https://github.com/Zyphra/ZONOS3-Mini.git}"
ENGINE_REV="${ENGINE_REV:-aaa1a9887046592759f950d60931141ff759a5ed}"

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
WORK="${ENGINE_WORKDIR:-$ROOT/.engine}"
BACKEND="auto"
CPU_FALLBACK=0
JOBS="${JOBS:-$( (nproc || sysctl -n hw.ncpu || echo 4) 2>/dev/null | head -1)}"

while [ $# -gt 0 ]; do
  case "$1" in
    --backend) BACKEND="$2"; shift 2 ;;
    --cpu-fallback) CPU_FALLBACK=1; shift ;;
    *) echo "option inconnue : $1" >&2; exit 2 ;;
  esac
done

case "$(uname -s)" in
  Darwin) OS=mac ;;
  MINGW*|MSYS*|CYGWIN*) OS=windows ;;
  *) OS=linux ;;
esac
EXE=""; [ "$OS" = windows ] && EXE=".exe"
TRIPLE="${TARGET_TRIPLE:-$(rustc -vV | sed -n 's/^host: //p')}"
[ -n "$TRIPLE" ] || die "impossible de déterminer la plateforme (rustc -vV)"

if [ "$BACKEND" = auto ]; then
  if [ "$OS" = mac ]; then BACKEND=metal
  elif command -v glslc >/dev/null 2>&1; then BACKEND=vulkan
  else BACKEND=cpu; fi
fi
echo "==> Moteur ZONOS3 @ ${ENGINE_REV:0:10}, backend=$BACKEND, cible=$TRIPLE"

# 1. Sources (clone superficiel à la révision voulue + sous-modules nécessaires uniquement)
if [ ! -d "$WORK/src/.git" ]; then
  mkdir -p "$WORK"
  git init -q "$WORK/src"
  git -C "$WORK/src" remote add origin "$ENGINE_REPO"
fi
if [ "$(git -C "$WORK/src" rev-parse HEAD 2>/dev/null || true)" != "$ENGINE_REV" ]; then
  git -C "$WORK/src" fetch -q --depth 1 origin "$ENGINE_REV"
  git -C "$WORK/src" checkout -q --force FETCH_HEAD
fi
git -C "$WORK/src" submodule update --init --depth 1 servers/ggml/ggml third_party/zyphra-textnorm

USE_NINJA=0
if [ "$OS" = windows ] && command -v ninja >/dev/null 2>&1; then USE_NINJA=1; fi

build() { # $1 = dossier de build, $2... = options CMake
  dir="$1"; shift
  echo "==> Configuration ($dir)"
  if [ "$USE_NINJA" = 1 ]; then
    cmake -S "$WORK/src/servers/ggml" -B "$WORK/$dir" -G Ninja -DCMAKE_BUILD_TYPE=Release \
      -DBUILD_SHARED_LIBS=OFF -DGGML_NATIVE=OFF -DZONOS3_APP=OFF "$@"
  else
    cmake -S "$WORK/src/servers/ggml" -B "$WORK/$dir" -DCMAKE_BUILD_TYPE=Release \
      -DBUILD_SHARED_LIBS=OFF -DGGML_NATIVE=OFF -DZONOS3_APP=OFF "$@"
  fi
  echo "==> Compilation ($dir, $JOBS tâches en parallèle) : 10 à 30 minutes la première fois"
  cmake --build "$WORK/$dir" --config Release -j "$JOBS" --target zonos3-server spk-encoder-cli
}

find_bin() { # $1 = dossier, $2 = nom
  f="$(find "$WORK/$1" -type f \( -name "$2" -o -name "$2.exe" \) | head -1)"
  [ -n "$f" ] || die "$2 n'a pas été produit dans $WORK/$1 : voir les messages de compilation ci-dessus."
  echo "$f"
}

case "$BACKEND" in
  metal)  build build-metal -DGGML_METAL=ON -DGGML_METAL_EMBED_LIBRARY=ON; MAIN=build-metal ;;
  vulkan) build build-vulkan -DGGML_VULKAN=ON; MAIN=build-vulkan ;;
  cuda)   build build-cuda -DGGML_CUDA=ON; MAIN=build-cuda ;;
  cpu)    build build-cpu; MAIN=build-cpu ;;
  *) echo "backend inconnu : $BACKEND" >&2; exit 2 ;;
esac

OUT="$ROOT/src-tauri/binaries"
mkdir -p "$OUT"
SERVER_BIN="$(find_bin "$MAIN" zonos3-server)"
SPK_BIN="$(find_bin "$MAIN" spk-encoder-cli)"
cp "$SERVER_BIN" "$OUT/zonos3-server-$TRIPLE$EXE"
cp "$SPK_BIN" "$OUT/spk-encoder-cli-$TRIPLE$EXE"

# Build de secours sans carte graphique (machines sans pilote Vulkan, machines virtuelles…).
if [ "$CPU_FALLBACK" = 1 ] && [ "$BACKEND" != cpu ] && [ "$BACKEND" != metal ]; then
  build build-cpu
  CPU_BIN="$(find_bin build-cpu zonos3-server)"
  cp "$CPU_BIN" "$OUT/zonos3-server-cpu-$TRIPLE$EXE"
else
  # Le binaire principal sait déjà tourner sur le processeur (--cpu) : on le réutilise.
  cp "$OUT/zonos3-server-$TRIPLE$EXE" "$OUT/zonos3-server-cpu-$TRIPLE$EXE"
fi
chmod +x "$OUT"/*-"$TRIPLE"* 2>/dev/null || true
for b in zonos3-server zonos3-server-cpu spk-encoder-cli; do
  [ -f "$OUT/$b-$TRIPLE$EXE" ] || die "$OUT/$b-$TRIPLE$EXE manquant"
done
echo "==> Binaires prêts dans $OUT :"
ls -la "$OUT"

#!/usr/bin/env bash
# Prueba Tigrito con fotos y videos reales firmados con C2PA y comprueba el resultado con
# c2patool, el lector oficial del proyecto C2PA (independiente de Tigrito).
#
# Uso: probar-c2pa.sh <commit de c2pa-rs> <commit de public-testfiles> <versión de c2patool | latest>
set -euo pipefail
REF_RS="$1"
REF_PUBLICOS="$2"
VERSION="$3"
DIR="$RUNNER_TEMP/c2pa"
rm -rf "$DIR"
mkdir -p "$DIR"

# Archivos de prueba del SDK oficial (Adobe, varias ediciones, CAWG, PNG, WebP, HEIC, AVIF).
for f in C.jpg CA.jpg CACA.jpg adobe-20220124-E-clm-CAICAI.jpg C_with_CAWG_data.jpg boxhash.jpg no_manifest.jpg \
         sample1.png sample1.webp sample1.heic sample1.heif sample1.avif test_xmp.webp; do
  curl -sSfL -o "$DIR/$f" "https://raw.githubusercontent.com/contentauth/c2pa-rs/$REF_RS/sdk/tests/fixtures/$f"
done
# Fotos firmadas al momento de tomarlas: cámara Nikon y app de cámara Truepic
# (repositorio público de archivos de prueba de C2PA).
for f in nikon-20221019-building.jpeg truepic-20230212-camera.jpg; do
  curl -sSfL -o "$DIR/$f" "https://raw.githubusercontent.com/c2pa-org/public-testfiles/$REF_PUBLICOS/legacy/1.4/image/jpeg/$f"
done

# Videos: MP4 del SDK oficial (normal, antiguo y fragmentado) y un video
# grabado con la app de cámara Truepic.
for f in video1.mp4 legacy.mp4 dashinit.mp4; do
  curl -sSfL -o "$DIR/$f" "https://raw.githubusercontent.com/contentauth/c2pa-rs/$REF_RS/sdk/tests/fixtures/$f"
done
curl -sSfL -o "$DIR/truepic-20230212-zoetrope.mp4" \
  "https://raw.githubusercontent.com/c2pa-org/public-testfiles/$REF_PUBLICOS/legacy/1.4/video/mp4/truepic-20230212-zoetrope.mp4"

# c2patool para Linux.
if [ "$VERSION" = "latest" ]; then
  VERSION=$(curl -sSf "https://api.github.com/repos/contentauth/c2pa-rs/releases?per_page=100" \
    | jq -r '[.[] | select(.tag_name | startswith("c2patool-v"))][0].tag_name')
fi
echo "Usando $VERSION"
curl -sSfL -o "$RUNNER_TEMP/c2patool.tar.gz" \
  "https://github.com/contentauth/c2pa-rs/releases/download/$VERSION/$VERSION-x86_64-unknown-linux-gnu.tar.gz"
rm -rf "$RUNNER_TEMP/c2patool" && mkdir -p "$RUNNER_TEMP/c2patool"
tar -xzf "$RUNNER_TEMP/c2patool.tar.gz" -C "$RUNNER_TEMP/c2patool"
C2PATOOL=$(find "$RUNNER_TEMP/c2patool" -type f -name c2patool | head -1)
chmod +x "$C2PATOOL"
"$C2PATOOL" --version

verificar() {
  # Primero, que c2patool sí lea una foto firmada (si no, la prueba no vale nada).
  for f in C.jpg video1.mp4; do
    "$C2PATOOL" "$DIR/$f" > /dev/null || { echo "::error::c2patool no lee $f"; exit 1; }
  done
  local fallos=0
  for f in "$DIR"/sin-ia/*; do
    if salida=$("$C2PATOOL" "$f" 2>&1); then
      echo "::error::$(basename "$f"): c2patool todavía encuentra Content Credentials"
      echo "$salida" | head -20
      fallos=1
    else
      echo "OK $(basename "$f"): $(echo "$salida" | tail -1)"
    fi
  done
  [ "$fallos" -eq 0 ]
}

echo "== Solo la marca de IA (con datos privados) =="
TIGRITO_FOTOS="$DIR" cargo test -p tigrito-nucleo fotos_reales -- --ignored --nocapture
verificar
echo "== Limpieza profunda =="
TIGRITO_PROFUNDA=1 TIGRITO_FOTOS="$DIR" cargo test -p tigrito-nucleo fotos_reales -- --ignored
verificar

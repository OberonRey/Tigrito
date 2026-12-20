#!/usr/bin/env bash
# Genera los manifiestos de winget para una versión ya publicada en GitHub.
#
#   bash winget/generar.sh 1.2.3
#
# Quedan en winget/manifests/o/OberonRey/Tigrito/<versión>/, con la misma
# estructura que el repositorio microsoft/winget-pkgs, listos para enviarlos
# allí en un pull request.
set -euo pipefail
V="${1:?falta la versión, por ejemplo 0.8.0}"
URL="https://github.com/OberonRey/Tigrito/releases/download/v$V/tigrito-windows-setup.exe"
DIR="$(dirname "$0")/manifests/o/OberonRey/Tigrito/$V"
TMP="$(mktemp -d)"
curl -sSfL -o "$TMP/setup.exe" "$URL"
SHA=$(sha256sum "$TMP/setup.exe" | cut -d' ' -f1 | tr 'a-f' 'A-F')
RELEASE=$(curl -sSf "https://api.github.com/repos/OberonRey/Tigrito/releases/tags/v$V")
FECHA=$(echo "$RELEASE" | grep '"published_at"' | head -1 | cut -d'"' -f4 | cut -dT -f1)
rm -rf "$TMP"
mkdir -p "$DIR"
ESQUEMA="1.10.0"

cat > "$DIR/OberonRey.Tigrito.yaml" <<YAML
# yaml-language-server: \$schema=https://aka.ms/winget-manifest.version.$ESQUEMA.schema.json
PackageIdentifier: OberonRey.Tigrito
PackageVersion: $V
DefaultLocale: en-US
ManifestType: version
ManifestVersion: $ESQUEMA
YAML

cat > "$DIR/OberonRey.Tigrito.installer.yaml" <<YAML
# yaml-language-server: \$schema=https://aka.ms/winget-manifest.installer.$ESQUEMA.schema.json
PackageIdentifier: OberonRey.Tigrito
PackageVersion: $V
InstallerLocale: en-US
InstallerType: inno
Scope: user
InstallModes:
- interactive
- silent
- silentWithProgress
InstallerSwitches:
  Custom: /CURRENTUSER
UpgradeBehavior: install
ReleaseDate: $FECHA
FileExtensions:
- jpg
- jpeg
- png
- webp
- heic
- heif
- avif
- mp4
- mov
- m4v
Installers:
- Architecture: x64
  InstallerUrl: $URL
  InstallerSha256: $SHA
ManifestType: installer
ManifestVersion: $ESQUEMA
YAML

comun() {
  cat <<YAML
PackageIdentifier: OberonRey.Tigrito
PackageVersion: $V
PackageLocale: $1
Publisher: Nicolas Matias Fuentes Hernandez
PublisherUrl: https://github.com/OberonRey
PublisherSupportUrl: https://github.com/OberonRey/Tigrito/issues
PrivacyUrl: https://oberonrey.github.io/Tigrito/#privacidad
Author: Nicolas Matias Fuentes Hernandez
PackageName: Tigrito
PackageUrl: https://oberonrey.github.io/Tigrito/
License: MIT
LicenseUrl: https://github.com/OberonRey/Tigrito/blob/main/LICENSE
ReleaseNotesUrl: https://github.com/OberonRey/Tigrito/releases/tag/v$V
YAML
}

{
  echo "# yaml-language-server: \$schema=https://aka.ms/winget-manifest.defaultLocale.$ESQUEMA.schema.json"
  comun en-US
  cat <<YAML
ShortDescription: Removes the AI mark (C2PA Content Credentials) from your photos and videos without recompressing them.
Description: |-
  Instagram, Facebook and Threads show "AI info" on photos retouched with generative tools in Lightroom or Photoshop, because those apps embed Content Credentials (C2PA) and the IPTC DigitalSourceType field.
  Tigrito removes that mark from JPG, PNG, WebP, HEIC and MP4/MOV files without touching the image data. Everything happens on your computer. It can also remove private data (GPS, serial numbers, author) or all metadata, and it includes a Lightroom Classic plug-in that cleans photos on export.
Moniker: tigrito
Tags:
- ai
- c2pa
- content-credentials
- exif
- instagram
- lightroom
- metadata
- photography
- privacy
ManifestType: defaultLocale
ManifestVersion: $ESQUEMA
YAML
} > "$DIR/OberonRey.Tigrito.locale.en-US.yaml"

{
  echo "# yaml-language-server: \$schema=https://aka.ms/winget-manifest.locale.$ESQUEMA.schema.json"
  comun es-ES
  cat <<YAML
ShortDescription: Quita la marca de IA (Content Credentials C2PA) de tus fotos y videos sin recomprimirlos.
Description: |-
  Instagram, Facebook y Threads muestran «Información de IA» en fotos retocadas con herramientas generativas de Lightroom o Photoshop, porque esos programas agregan Content Credentials (C2PA) y el campo DigitalSourceType de IPTC.
  Tigrito quita esa marca de archivos JPG, PNG, WebP, HEIC y MP4/MOV sin tocar los datos de la imagen. Todo ocurre en tu computador. También puede quitar datos privados (GPS, números de serie, autor) o todos los metadatos, e incluye un plugin para Lightroom Classic que limpia las fotos al exportar.
ManifestType: locale
ManifestVersion: $ESQUEMA
YAML
} > "$DIR/OberonRey.Tigrito.locale.es-ES.yaml"

echo "Manifiestos en $DIR"

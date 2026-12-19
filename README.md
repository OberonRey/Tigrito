<img src="assets/icono.png" width="72" align="right" alt="Tigrito icon">

# Tigrito

**English** · [Español](README.es.md)

**Tigrito** is a small desktop app for **Windows, macOS and Linux**, written in Rust, that removes the metadata that makes Instagram (and other Meta apps) show the **"AI info"** label on your photos. It can also remove private data such as your GPS location.

**[⬇ Download the latest version](https://github.com/OberonRey/Tigrito/releases/latest)**: no installation needed.

| Light mode | Dark mode |
|---|---|
| ![Tigrito in light mode, with a photo's AI mark and edit history](docs/captura.png) | ![Tigrito in dark mode, in English, comparing before and after](docs/captura-oscuro.png) |

The interface is in English or Spanish, following your system language.

## Why?

If you remove a wire or a spot with **Generative Remove** in Lightroom or **Generative Fill** in Photoshop, Instagram may label your whole photo as "made with AI", even though it is a real photograph. That happens because Adobe writes into the file:

- **Content Credentials (C2PA):** a signed manifest saying the photo was edited with AI.
- **IPTC `DigitalSourceType` in the XMP:** a field with values such as `compositeWithTrainedAlgorithmicMedia`.

Tigrito removes both. **The image itself is untouched:** the pixel data is copied byte for byte, with no recompression, so quality is identical.

## Features

- **JPG, PNG, WebP and HEIC/HEIF/AVIF.**
- **Photo details:** click a photo to see a preview and what Tigrito found: how many signed edits the Content Credentials hold, which tool left them (for example *Generate Fill*), who signed them (for example *Adobe Firefly*).
- **Edit history:** a timeline of every edit recorded in the Content Credentials, with date and time.
- **Before and after:** see what will be removed and what is kept (location, serial number, author, camera, lens, date). After cleaning, removed data is shown struck through.
- **Thumbnails** in the list, so you can recognize your photos at a glance.
- **Optional privacy cleanup:** also removes the **GPS location** (including city and country), the camera and lens **serial numbers**, and the **author's name**. Date, camera, lens and copyright are kept.
- **Clean, modern window** with its own title bar and the [Manrope](https://github.com/googlefonts/manrope) typeface.
- **Light and dark mode**, remembered between sessions.
- **Update notice:** if there is a newer version on GitHub, a discreet link shows up in the header.
- Remembers where to save and whether privacy cleanup is on.

## Usage

1. Open Tigrito.
2. Drag photos or folders into the window, or use **Add photos** / **Add folder**. You can also drop photos onto the app icon or use "Open with".
3. Click a photo to see its details.
4. Choose where to save (**Save to**):
   - **"no-ai" subfolder** (recommended): your originals are not modified.
   - **Replace originals.**
5. Turn on **Also remove GPS, serial no. and author** if you want.
6. Click **Remove mark** / **Clean**.

Only photos that had something to remove are saved. Adding a folder does not include its subfolders.

### Opening it for the first time

- **Windows** may show "Windows protected your PC" because the app is not code-signed. Click **More info → Run anyway**.
- **macOS:** unzip, move `Tigrito.app` to Applications, then **right-click → Open** the first time (the app is not notarized by Apple).
- **Linux:** extract the `.tar.gz` and run `./tigrito`. A `tigrito.desktop` file is included.

## How it works

Each format stores metadata differently:

| Format | Content Credentials (C2PA) | XMP | EXIF |
|---|---|---|---|
| JPEG | `APP11` segments (JUMBF) | `APP1` | `APP1` |
| PNG | `caBX` chunk | `iTXt` chunk | `eXIf` chunk |
| WebP | `C2PA` chunk | `XMP ` chunk | `EXIF` chunk |
| HEIC/AVIF | `uuid` box | inside the file | inside the file |

Tigrito removes the C2PA blocks, removes `DigitalSourceType` from the XMP only when its value means AI (`trainedAlgorithmicMedia`, `compositeWithTrainedAlgorithmicMedia`, `algorithmicMedia`, `compositeSynthetic`) and, with privacy cleanup, removes the GPS, serial number and author entries from EXIF and XMP.

In HEIC/AVIF, data is referenced by absolute position, so nothing is moved: the C2PA box becomes a zero-filled `free` box and the XMP and EXIF are cleaned in place, keeping their length.

After cleaning, Tigrito checks the result: it re-analyzes it, makes sure nothing is left and that the image data is identical. If anything is off, nothing is saved. It writes a temporary file first and renames it at the end, so a photo is never left half-written.

The update check sends a single request to the GitHub API at startup. No data about your photos ever leaves your computer.

## Code

| File | What it does |
|---|---|
| [`src/limpieza/`](src/limpieza) | Analysis and cleanup: one module per format, plus XMP, EXIF and C2PA |
| [`src/main.rs`](src/main.rs) | The window, built with [egui](https://github.com/emilk/egui) |
| [`src/vista.rs`](src/vista.rs) | Previews (JPEGs are decoded at reduced size) |
| [`src/textos.rs`](src/textos.rs) | Spanish and English texts |
| [`src/actualizacion.rs`](src/actualizacion.rs) | New version check |

## Building

You need [Rust](https://rustup.rs/) 1.88 or newer.

```sh
cargo build --release
```

On Linux you also need: `libxcb-render0-dev libxcb-shape0-dev libxcb-xfixes0-dev libxkbcommon-dev libssl-dev`.

Pushing a `v*` tag makes GitHub Actions build the Windows, macOS and Linux versions and publish the release.

## Tests

```sh
cargo test
```

To test with real photos (clean copies go to `<folder>/sin-ia`):

```sh
TIGRITO_FOTOS=/path/to/photos cargo test --release -- --ignored --nocapture
```

## Limitations

- Some cameras also store the serial number inside their private *MakerNote* block; that one is not removed.
- It removes the marks stored in the metadata. Meta may also use other methods to detect AI-generated content.
- If you export the photo again from Photoshop with Content Credentials enabled, the mark comes back.
- Use it responsibly: it is meant for real photos with small retouches, not for passing off AI-generated images as real photographs.

## License

[MIT](LICENSE) © Nicolas Matias Fuentes Hernandez

The Manrope typeface is © The Manrope Project Authors, under the [SIL Open Font License](assets/fuentes/OFL.txt).

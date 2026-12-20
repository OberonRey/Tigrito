<img src="assets/icono.png" width="72" align="right" alt="Tigrito icon">

# Tigrito

**English** · [Español](README.es.md)

**Tigrito** is a small desktop app for **Windows, macOS and Linux**, written in Rust, that removes the metadata that makes Instagram (and other Meta apps) show the **"AI info"** label on your photos. It can also remove private data such as your GPS location.

**[⬇ Download the latest version](https://github.com/OberonRey/Tigrito/releases/latest)** · **[Use it in your browser](https://oberonrey.github.io/Tigrito/)**, nothing to install: photos are processed on your device. · **Website:** [oberonrey.github.io/Tigrito](https://oberonrey.github.io/Tigrito/)

| Light mode | Dark mode |
|---|---|
| ![Tigrito in light mode, with a photo's AI mark and edit history](docs/captura.png) | ![Tigrito in dark mode, in English, comparing before and after](docs/captura-oscuro.png) |

The interface is in English, Spanish, Portuguese, French, German or Italian, following your system language.

## Why?

If you remove a wire or a spot with **Generative Remove** in Lightroom or **Generative Fill** in Photoshop, Instagram may label your whole photo as "made with AI", even though it is a real photograph. That happens because Adobe writes into the file:

- **Content Credentials (C2PA):** a signed manifest saying the photo was edited with AI.
- **IPTC `DigitalSourceType` in the XMP:** a field with values such as `compositeWithTrainedAlgorithmicMedia`.

Tigrito removes both. **The image itself is untouched:** the pixel data is copied byte for byte, with no recompression, so quality is identical.

## Features

- **JPG, PNG, WebP and HEIC/HEIF/AVIF photos, and MP4/MOV videos.** Videos are never loaded whole into memory: only their metadata is read, so a multi-GB video is cleaned in seconds.
- **Photo details:** click a photo to see a preview and what Tigrito found: how many signed edits the Content Credentials hold, which tool left them (for example *Generate Fill*), who signed them (for example *Adobe Firefly*).
- **Edit history:** a timeline of every edit recorded in the Content Credentials, with date and time.
- **Before and after:** see what will be removed and what is kept (location, serial number, author, camera, lens, date). After cleaning, removed data is shown struck through.
- **Thumbnails** in the list, so you can recognize your photos at a glance.
- **Three cleanup levels:**
  - **Only the AI mark** (default): removes the Content Credentials and the AI mark; everything else is kept.
  - **AI mark and private data:** also removes the **GPS location** (including city and country), the camera and lens **serial numbers**, and the **author's name**.
  - **Deep clean:** removes **all metadata** (EXIF, XMP, IPTC, comments, C2PA and extra images at the end of some JPEGs). Only the color profile (ICC) and orientation are kept, since they are part of how the photo looks. HDR photos become standard photos.
- **Clean, modern window** with its own title bar and the [Manrope](https://github.com/googlefonts/manrope) typeface.
- **Light and dark mode**, remembered between sessions.
- **Update notice:** if there is a newer version on GitHub, a discreet link shows up in the header. You can turn it off in Settings.
- **Settings** (gear icon): interface language (automatic or one of six), **Clean on drop** (one-click mode: photos are cleaned as soon as you add them) and the update notice.
- **Verified result:** after cleaning, Tigrito reads each photo again and confirms it no longer has the mark Instagram, Facebook and Threads read. In CI, every change is also checked with `c2patool`, the official C2PA reader, on real signed photos (Adobe, Nikon, a Pixel phone via Truepic), and a monthly job repeats it with the latest C2PA test files.
- **On your phone:** the website can be installed as an app on Android (Chrome → Install app), and then photos can be sent to Tigrito from the gallery's **Share** menu.
- Remembers where to save and whether privacy cleanup is on.
- **Lightroom Classic plug-in:** the installer can add it (it is pre-selected when Lightroom Classic is installed). In the **Export** window, under **Post-Process Actions**, add **Remove the AI mark (Tigrito)** and pick the level: every photo comes out clean on export, with no extra step. For Mac or the portable version it is available on its own as [`tigrito-lightroom.zip`](https://github.com/OberonRey/Tigrito/releases/latest/download/tigrito-lightroom.zip) (File → Plug-in Manager → Add).
- **iPhone:** open the website in Safari, pick your photos and, when done, tap **Share** to save them to Photos or send them to Instagram.
- **Headless mode**, for other programs or scripts: `tigrito --limpiar [--nivel 0|1|2] [--reemplazar] file…` (exits with 0 if everything went well and 1 if any file failed).

## Usage

1. Open Tigrito.
2. Drag photos or folders into the window, or use **Add photos** / **Add folder**. You can also drop photos onto the app icon or use "Open with".
3. Click a photo to see its details.
4. Choose where to save (**Save to**):
   - **"no-ai" subfolder** (recommended): your originals are not modified.
   - **Replace originals.**
5. Choose what to remove (**Remove**). Hover over each option to see what it does.
6. Click **Remove mark** / **Clean**.

Only photos that had something to remove are saved. Adding a folder does not include its subfolders.

### Downloads

| System | File |
|---|---|
| Windows (installer) | [`tigrito-windows-setup.exe`](https://github.com/OberonRey/Tigrito/releases/latest/download/tigrito-windows-setup.exe) |
| Windows (portable) | [`tigrito-windows-portable.exe`](https://github.com/OberonRey/Tigrito/releases/latest/download/tigrito-windows-portable.exe) |
| macOS (Apple Silicon and Intel) | [`tigrito-macos.zip`](https://github.com/OberonRey/Tigrito/releases/latest/download/tigrito-macos.zip) |
| Linux | [`tigrito-linux-x64.tar.gz`](https://github.com/OberonRey/Tigrito/releases/latest/download/tigrito-linux-x64.tar.gz) |

The installer installs for your user only (no administrator rights needed), adds Tigrito to the Start menu and can add **Clean with Tigrito** to the right-click menu of photos and folders, plus the Lightroom Classic plug-in. Uninstall it from Windows Settings → Apps.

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
| MP4/MOV | `uuid` box | `uuid` box or `moov/udta/XMP_` | — (location in `©xyz` and QuickTime keys) |

Tigrito removes the C2PA blocks, removes `DigitalSourceType` from the XMP only when its value means AI (`trainedAlgorithmicMedia`, `compositeWithTrainedAlgorithmicMedia`, `algorithmicMedia`, `compositeSynthetic`) and, with privacy cleanup, removes the GPS, serial number and author entries from EXIF and XMP.

In HEIC/AVIF and in videos, data is referenced by absolute position, so nothing is moved: the C2PA box becomes a zero-filled `free` box and the XMP, EXIF and location are cleaned in place, keeping their length. In videos, deep clean also turns the `udta` and `meta` metadata boxes into padding.

After cleaning, Tigrito checks the result: it re-analyzes it, makes sure nothing is left and that the image data is identical. If anything is off, nothing is saved. It writes a temporary file first and renames it at the end, so a photo is never left half-written.

The update check sends a single request to the GitHub API at startup (it can be turned off in Settings). No data about your photos ever leaves your computer.

## Code

| File | What it does |
|---|---|
| [`nucleo/`](nucleo) | The core library (analysis and cleanup): one module per format, plus XMP, EXIF and C2PA. Used by the desktop app and the web version |
| [`web/`](web) | The website, and the in-browser version (`web/wasm`, the core compiled to WebAssembly) |
| [`src/main.rs`](src/main.rs) | The window, built with [egui](https://github.com/emilk/egui) |
| [`src/vista.rs`](src/vista.rs) | Previews (JPEGs are decoded at reduced size) |
| [`src/textos.rs`](src/textos.rs) | Interface texts in six languages |
| [`src/actualizacion.rs`](src/actualizacion.rs) | New version check |
| [`lightroom/`](lightroom) | The Lightroom Classic plug-in (Lua) |
| [`tienda/`](tienda) | The MSIX package for the Microsoft Store |
| [`winget/`](winget) | Generates the `winget` manifests |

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
TIGRITO_FOTOS=/path/to/photos cargo test --release -p tigrito-nucleo -- --ignored --nocapture
```

## Limitations

- Some cameras also store the serial number inside their private *MakerNote* block; that one is not removed.
- It removes the marks stored in the metadata. Meta may also use other methods to detect AI-generated content.
- If you export the photo again from Photoshop with Content Credentials enabled, the mark comes back.
- Use it responsibly: it is meant for real photos with small retouches, not for passing off AI-generated images as real photographs.

## Privacy policy

Tigrito works entirely on your computer: your photos and their data never leave it. The only network connection is the optional update check, which sends one request to the GitHub API (`api.github.com`) at startup to read the latest version number. It sends no data about you or your photos, and you can turn it off in **Settings → Notify about new versions**.

## Code signing policy

**For now, Windows releases are not signed.** Free signing has been requested from the [SignPath Foundation](https://signpath.org/) open-source program. If approved, releases will be signed under this policy: *free code signing provided by [SignPath.io](https://about.signpath.io/), certificate by [SignPath Foundation](https://signpath.org/)*.

- **Committers and reviewers:** [Nicolas Matias Fuentes Hernandez](https://github.com/OberonRey)
- **Approvers:** [Nicolas Matias Fuentes Hernandez](https://github.com/OberonRey)
- Every release is built by GitHub Actions from the public source code in this repository, and each signing request will be approved manually.
- Only Tigrito's own executable and installer will be signed.

## License

[MIT](LICENSE) © Nicolas Matias Fuentes Hernandez

The Manrope typeface is © The Manrope Project Authors, under the [SIL Open Font License](assets/fuentes/OFL.txt).

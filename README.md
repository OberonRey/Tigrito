# Tigrito

**English** · [Español](README.es.md)

**Tigrito** is a small Windows desktop app, written in Rust, that removes the metadata that makes Instagram (and other Meta apps) show the **"AI info"** label on your JPG photos.

**[⬇ Download the latest version](https://github.com/OberonRey/Tigrito/releases/latest)**: a single `.exe`, no installation needed.

| Light mode | Dark mode |
|---|---|
| ![Tigrito in light mode, listing photos: some clean, some with AI marks](docs/captura.png) | ![Tigrito in dark mode](docs/captura-oscuro.png) |

*The interface is in Spanish. Switch between light and dark mode with the button in the top-right corner; Tigrito remembers your choice.*

## Why?

If you remove a wire or a spot with **Generative Remove** in Lightroom or **Generative Fill** in Photoshop, Instagram may label your whole photo as "made with AI", even though it is a real photograph. That happens because Adobe writes into the file:

- **Content Credentials (C2PA):** a signed manifest saying the photo was edited with AI.
- **IPTC `DigitalSourceType` in the XMP:** a field with values such as `compositeWithTrainedAlgorithmicMedia`.

Tigrito removes both. **The image itself is untouched:** the pixel data is copied byte for byte, with no recompression, so quality is identical. All other metadata (EXIF, color profile, copyright) is kept.

## Usage

1. Open `tigrito.exe`.
2. Drag photos or folders into the window, or use **Agregar fotos…** (add photos) / **Agregar carpeta…** (add folder). You can also drop photos onto the `.exe` or use "Open with".
3. The list shows which photos are clean (*Limpia*) and which have an AI mark (*Tiene marca de IA*).
4. Choose where to save:
   - **In a `sin-ia` subfolder** (recommended): your originals are not modified.
   - **Replacing the originals.**
5. Click **Quitar marcas de IA** (remove AI marks).

Only photos that had a mark are saved. Adding a folder does not include its subfolders.

Windows may show "Windows protected your PC" because the executable is not code-signed. Click **More info → Run anyway**.

## How it works

A JPEG is a list of segments (metadata) followed by the compressed image data. Tigrito:

1. Walks the segments up to the start of the image data (the SOS marker).
2. Removes the **APP11** segments holding **JUMBF** boxes of a **C2PA** manifest, including continuation segments.
3. In the **XMP** (APP1), removes `DigitalSourceType` only when its value means AI (`trainedAlgorithmicMedia`, `compositeWithTrainedAlgorithmicMedia`, `algorithmicMedia`, `compositeSynthetic`). If the mark is in the extended XMP, that block is removed entirely.
4. Copies the image data as is.
5. Verifies the result: re-analyzes it and checks that no marks are left and the image data is identical. If anything is off, nothing is saved.
6. Writes a temporary file first and renames it at the end, so a photo is never left half-written.

The logic lives in [`src/limpieza.rs`](src/limpieza.rs) and the window (built with [egui](https://github.com/emilk/egui)) in [`src/main.rs`](src/main.rs).

## Building

You need [Rust](https://rustup.rs/) 1.85 or newer.

```sh
cargo build --release
```

The executable ends up in `target/release/tigrito.exe`.

## Tests

```sh
cargo test
```

To test with real photos (clean copies go to `<folder>/sin-ia`):

```sh
TIGRITO_FOTOS=/path/to/photos cargo test --release -- --ignored --nocapture
```

## Limitations

- JPG only. PNG, HEIC and WebP store C2PA differently.
- It removes the marks stored in the metadata. Meta may also use other methods to detect AI-generated content.
- If you export the photo again from Photoshop with Content Credentials enabled, the mark comes back.
- Use it responsibly: it is meant for real photos with small retouches, not for passing off AI-generated images as real photographs.

## License

[MIT](LICENSE) © Nicolas Matias Fuentes Hernandez

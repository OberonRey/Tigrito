# Tigrito

[English](README.md) · **Español**

**Tigrito** es una aplicación de escritorio para Windows, escrita en Rust, que quita de tus fotos JPG los metadatos que hacen que Instagram (y otras redes de Meta) les pongan la etiqueta **"Información de IA"**.

**[⬇ Descargar la última versión](https://github.com/OberonRey/Tigrito/releases/latest)**: un solo `.exe`, sin instalación.

| Modo claro | Modo oscuro |
|---|---|
| ![Tigrito en modo claro, con una lista de fotos: algunas limpias y otras con marca de IA](docs/captura.png) | ![Tigrito en modo oscuro](docs/captura-oscuro.png) |

Cambia entre modo claro y oscuro con el botón de arriba a la derecha; Tigrito recuerda tu elección.

## ¿Por qué?

Si quitas un cable o una mancha con **Eliminar generativo** en Lightroom o con **Relleno generativo** en Photoshop, Instagram puede etiquetar como "hecha con IA" toda tu foto, aunque sea una foto real. Es porque Adobe guarda en el archivo:

- **Content Credentials (C2PA):** un manifiesto firmado que dice que la foto se editó con IA.
- **`DigitalSourceType` de IPTC en el XMP:** un campo con valores como `compositeWithTrainedAlgorithmicMedia`.

Tigrito quita esas dos marcas. **No toca la imagen:** los datos de los píxeles se copian byte a byte, sin recomprimir, así que la calidad queda idéntica. El resto de los metadatos (EXIF, perfil de color, copyright) se mantiene.

## Uso

1. Abre `tigrito.exe`.
2. Arrastra fotos o carpetas a la ventana, o usa **Agregar fotos…** / **Agregar carpeta…**. También puedes soltar las fotos encima del `.exe` o usar "Abrir con".
3. La lista muestra qué fotos están limpias y cuáles tienen marca de IA.
4. Elige dónde guardar:
   - **En una subcarpeta `sin-ia`** (recomendado): los originales no se tocan.
   - **Reemplazando los originales.**
5. Pulsa **Quitar marcas de IA**.

Solo se guardan las fotos que tenían marca. Al agregar una carpeta no se revisan sus subcarpetas.

Windows puede mostrar "Windows protegió su PC" porque el ejecutable no está firmado. Pulsa **Más información → Ejecutar de todas formas**.

## Cómo funciona

Un JPEG es una lista de segmentos (metadatos) seguida de los datos de imagen comprimidos. Tigrito:

1. Recorre los segmentos hasta el inicio de los datos de imagen (marcador SOS).
2. Borra los segmentos **APP11** que contienen cajas **JUMBF** de un manifiesto **C2PA**, incluidos los de continuación.
3. En el **XMP** (APP1) borra `DigitalSourceType` solo si su valor indica IA (`trainedAlgorithmicMedia`, `compositeWithTrainedAlgorithmicMedia`, `algorithmicMedia`, `compositeSynthetic`). Si la marca está en el XMP extendido, se quita ese bloque entero.
4. Copia los datos de imagen tal cual.
5. Verifica el resultado: vuelve a analizarlo, comprueba que no quedan marcas y que los datos de imagen son idénticos. Si algo no cuadra, no guarda nada.
6. Escribe primero un archivo temporal y lo renombra al final, para que una foto nunca quede a medias.

La lógica está en [`src/limpieza.rs`](src/limpieza.rs) y la ventana (hecha con [egui](https://github.com/emilk/egui)) en [`src/main.rs`](src/main.rs).

## Compilar

Necesitas [Rust](https://rustup.rs/) 1.85 o superior.

```sh
cargo build --release
```

El ejecutable queda en `target/release/tigrito.exe`.

## Pruebas

```sh
cargo test
```

Para probar con fotos reales (guarda las limpias en `<carpeta>/sin-ia`):

```sh
TIGRITO_FOTOS=/ruta/a/fotos cargo test --release -- --ignored --nocapture
```

## Límites

- Solo JPG. En PNG, HEIC o WebP el C2PA va guardado de otra forma.
- Quita la marca que se lee en los metadatos. Meta también puede usar otros métodos para detectar contenido generado por IA.
- Si vuelves a exportar la foto desde Photoshop con Content Credentials activadas, la marca vuelve a aparecer.
- Úsalo con responsabilidad: está pensado para fotos reales con retoques pequeños, no para hacer pasar imágenes generadas por IA como fotos reales.

## Licencia

[MIT](LICENSE) © Nicolas Matias Fuentes Hernandez

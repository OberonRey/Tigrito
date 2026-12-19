<img src="assets/icono.png" width="72" align="right" alt="Icono de Tigrito">

# Tigrito

[English](README.md) · **Español**

**Tigrito** es una aplicación de escritorio para **Windows, macOS y Linux**, escrita en Rust, que quita de tus fotos los metadatos que hacen que Instagram (y otras redes de Meta) les pongan la etiqueta **"Información de IA"**. También puede quitar datos privados como la ubicación GPS.

**[⬇ Descargar la última versión](https://github.com/OberonRey/Tigrito/releases/latest)**: sin instalación.

| Modo claro | Modo oscuro |
|---|---|
| ![Tigrito en modo claro, con la marca de IA y el historial de ediciones de una foto](docs/captura.png) | ![Tigrito en modo oscuro, en inglés, comparando antes y después](docs/captura-oscuro.png) |

La interfaz está en español o en inglés, según el idioma del sistema.

## ¿Por qué?

Si quitas un cable o una mancha con **Eliminar generativo** en Lightroom o con **Relleno generativo** en Photoshop, Instagram puede etiquetar como "hecha con IA" toda tu foto, aunque sea una foto real. Es porque Adobe guarda en el archivo:

- **Content Credentials (C2PA):** un manifiesto firmado que dice que la foto se editó con IA.
- **`DigitalSourceType` de IPTC en el XMP:** un campo con valores como `compositeWithTrainedAlgorithmicMedia`.

Tigrito quita esas dos marcas. **No toca la imagen:** los datos de los píxeles se copian byte a byte, sin recomprimir, así que la calidad queda idéntica.

## Funciones

- **JPG, PNG, WebP y HEIC/HEIF/AVIF.**
- **Detalles de cada foto:** haz clic en una foto para ver una vista previa y lo que encontró Tigrito: cuántas ediciones firmadas tienen las Content Credentials, qué herramienta las dejó (por ejemplo *Generate Fill*) y quién las firmó (por ejemplo *Adobe Firefly*).
- **Historial de ediciones:** una línea de tiempo con cada edición registrada en las Content Credentials, con fecha y hora.
- **Antes y después:** ves qué se quitará y qué se conserva (ubicación, número de serie, autor, cámara, objetivo, fecha). Después de limpiar, lo quitado aparece tachado.
- **Miniaturas** en la lista, para reconocer tus fotos de un vistazo.
- **Limpieza de privacidad opcional:** quita también la **ubicación GPS** (incluidas ciudad y país), los **números de serie** de la cámara y del objetivo, y el **nombre del autor**. Se conservan la fecha, la cámara, el objetivo y el copyright.
- **Ventana limpia y moderna**, con barra de título propia y la tipografía [Manrope](https://github.com/googlefonts/manrope).
- **Modo claro y oscuro**, que se recuerda entre sesiones.
- **Aviso de versión nueva:** si hay una versión más reciente en GitHub, aparece un enlace discreto arriba.
- Recuerda dónde guardar y si la limpieza de privacidad está activada.

## Uso

1. Abre Tigrito.
2. Arrastra fotos o carpetas a la ventana, o usa **Agregar fotos** / **Agregar carpeta**. También puedes soltar las fotos encima del icono de la app o usar "Abrir con".
3. Haz clic en una foto para ver sus detalles.
4. Elige dónde guardar (**Guardar en**):
   - **Subcarpeta «sin-ia»** (recomendado): los originales no se tocan.
   - **Reemplazar originales.**
5. Activa **Quitar también GPS, n.º de serie y autor** si quieres.
6. Pulsa **Quitar marca** / **Limpiar**.

Solo se guardan las fotos que tenían algo que quitar. Al agregar una carpeta no se revisan sus subcarpetas.

### La primera vez que lo abres

- **Windows** puede mostrar "Windows protegió su PC" porque la app no está firmada. Pulsa **Más información → Ejecutar de todas formas**.
- **macOS:** descomprime, mueve `Tigrito.app` a Aplicaciones y la primera vez haz **clic derecho → Abrir** (la app no está notarizada por Apple).
- **Linux:** descomprime el `.tar.gz` y ejecuta `./tigrito`. Incluye un archivo `tigrito.desktop`.

## Cómo funciona

Cada formato guarda los metadatos de una forma distinta:

| Formato | Content Credentials (C2PA) | XMP | EXIF |
|---|---|---|---|
| JPEG | segmentos `APP11` (JUMBF) | `APP1` | `APP1` |
| PNG | bloque `caBX` | bloque `iTXt` | bloque `eXIf` |
| WebP | bloque `C2PA` | bloque `XMP ` | bloque `EXIF` |
| HEIC/AVIF | caja `uuid` | dentro del archivo | dentro del archivo |

Tigrito borra los bloques C2PA, quita `DigitalSourceType` del XMP solo si su valor indica IA (`trainedAlgorithmicMedia`, `compositeWithTrainedAlgorithmicMedia`, `algorithmicMedia`, `compositeSynthetic`) y, con la limpieza de privacidad, quita las entradas de GPS, número de serie y autor del EXIF y del XMP.

En HEIC/AVIF los datos se referencian por posición, así que no se mueve nada: la caja C2PA se convierte en una caja `free` llena de ceros, y el XMP y el EXIF se limpian en su sitio, con el mismo largo.

Después de limpiar, Tigrito verifica el resultado: lo vuelve a analizar, comprueba que no queda nada y que los datos de imagen son idénticos. Si algo no cuadra, no guarda nada. Escribe primero un archivo temporal y lo renombra al final, para que una foto nunca quede a medias.

El aviso de versión nueva hace una sola consulta a la API de GitHub al abrir la app. Ningún dato de tus fotos sale de tu computador.

## Código

| Archivo | Qué hace |
|---|---|
| [`src/limpieza/`](src/limpieza) | Análisis y limpieza: un módulo por formato, más XMP, EXIF y C2PA |
| [`src/main.rs`](src/main.rs) | La ventana, hecha con [egui](https://github.com/emilk/egui) |
| [`src/vista.rs`](src/vista.rs) | Vistas previas (los JPEG se decodifican reducidos) |
| [`src/textos.rs`](src/textos.rs) | Textos en español e inglés |
| [`src/actualizacion.rs`](src/actualizacion.rs) | Aviso de versión nueva |

## Compilar

Necesitas [Rust](https://rustup.rs/) 1.88 o superior.

```sh
cargo build --release
```

En Linux además necesitas: `libxcb-render0-dev libxcb-shape0-dev libxcb-xfixes0-dev libxkbcommon-dev libssl-dev`.

Al subir una etiqueta `v*`, GitHub Actions compila las versiones de Windows, macOS y Linux y publica el release.

## Pruebas

```sh
cargo test
```

Para probar con fotos reales (guarda las limpias en `<carpeta>/sin-ia`):

```sh
TIGRITO_FOTOS=/ruta/a/fotos cargo test --release -- --ignored --nocapture
```

## Límites

- Algunas cámaras guardan también el número de serie dentro de su bloque privado *MakerNote*; ese no se quita.
- Quita las marcas que se leen en los metadatos. Meta también puede usar otros métodos para detectar contenido generado por IA.
- Si vuelves a exportar la foto desde Photoshop con Content Credentials activadas, la marca vuelve a aparecer.
- Úsalo con responsabilidad: está pensado para fotos reales con retoques pequeños, no para hacer pasar imágenes generadas por IA como fotos reales.

## Licencia

[MIT](LICENSE) © Nicolas Matias Fuentes Hernandez

La tipografía Manrope es © The Manrope Project Authors, con licencia [SIL Open Font License](assets/fuentes/OFL.txt).

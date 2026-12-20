<img src="assets/icono.png" width="72" align="right" alt="Icono de Tigrito">

# Tigrito

[English](README.md) · **Español**

**Tigrito** es una aplicación de escritorio para **Windows, macOS y Linux**, escrita en Rust, que quita de tus fotos los metadatos que hacen que Instagram (y otras redes de Meta) les pongan la etiqueta **"Información de IA"**. También puede quitar datos privados como la ubicación GPS.

**[⬇ Descargar la última versión](https://github.com/OberonRey/Tigrito/releases/latest)** · **[Usarlo en el navegador](https://oberonrey.github.io/Tigrito/)**, sin instalar nada: las fotos se procesan en tu dispositivo. · **Web:** [oberonrey.github.io/Tigrito](https://oberonrey.github.io/Tigrito/)

| Modo claro | Modo oscuro |
|---|---|
| ![Tigrito en modo claro, con la marca de IA y el historial de ediciones de una foto](docs/captura.png) | ![Tigrito en modo oscuro, en inglés, comparando antes y después](docs/captura-oscuro.png) |

La interfaz está en español, inglés, portugués, francés, alemán o italiano, según el idioma del sistema.

## ¿Por qué?

Si quitas un cable o una mancha con **Eliminar generativo** en Lightroom o con **Relleno generativo** en Photoshop, Instagram puede etiquetar como "hecha con IA" toda tu foto, aunque sea una foto real. Es porque Adobe guarda en el archivo:

- **Content Credentials (C2PA):** un manifiesto firmado que dice que la foto se editó con IA.
- **`DigitalSourceType` de IPTC en el XMP:** un campo con valores como `compositeWithTrainedAlgorithmicMedia`.

Tigrito quita esas dos marcas. **No toca la imagen:** los datos de los píxeles se copian byte a byte, sin recomprimir, así que la calidad queda idéntica.

## Funciones

- **Fotos JPG, PNG, WebP y HEIC/HEIF/AVIF, y videos MP4/MOV.** Los videos no se cargan enteros en memoria: solo se leen sus metadatos, así que un video de varios GB se limpia en segundos.
- **Detalles de cada foto:** haz clic en una foto para ver una vista previa y lo que encontró Tigrito: cuántas ediciones firmadas tienen las Content Credentials, qué herramienta las dejó (por ejemplo *Generate Fill*) y quién las firmó (por ejemplo *Adobe Firefly*).
- **Historial de ediciones:** una línea de tiempo con cada edición registrada en las Content Credentials, con fecha y hora.
- **Antes y después:** ves qué se quitará y qué se conserva (ubicación, número de serie, autor, cámara, objetivo, fecha). Después de limpiar, lo quitado aparece tachado.
- **Miniaturas** en la lista, para reconocer tus fotos de un vistazo.
- **Tres niveles de limpieza:**
  - **Solo la marca de IA** (por defecto): quita las Content Credentials y la marca de IA; todo lo demás se conserva.
  - **Marca de IA y datos privados:** quita también la **ubicación GPS** (incluidas ciudad y país), los **números de serie** de la cámara y del objetivo, y el **nombre del autor**.
  - **Limpieza profunda:** quita **todos los metadatos** (EXIF, XMP, IPTC, comentarios, C2PA y las imágenes extra que algunos JPEG llevan al final). Solo se conservan el perfil de color (ICC) y la orientación, que son parte de cómo se ve la foto. Las fotos HDR quedan como fotos normales.
- **Ventana limpia y moderna**, con barra de título propia y la tipografía [Manrope](https://github.com/googlefonts/manrope).
- **Modo claro y oscuro**, que se recuerda entre sesiones.
- **Aviso de versión nueva:** si hay una versión más reciente en GitHub, aparece un enlace discreto arriba. Se puede desactivar en la configuración.
- **Configuración** (icono de engranaje): idioma de la interfaz (automático o uno de los seis), **Limpiar al soltar** (modo un clic: las fotos se limpian en cuanto las agregas) y el aviso de versión nueva.
- **Resultado verificado:** después de limpiar, Tigrito vuelve a leer cada foto y confirma que ya no tiene la marca que leen Instagram, Facebook y Threads. En GitHub, cada cambio se comprueba además con `c2patool`, el lector oficial de C2PA, en fotos firmadas reales (Adobe, Nikon y un Pixel vía Truepic), y una tarea mensual lo repite con los archivos de prueba de C2PA más recientes.
- **Plugin para Lightroom Classic:** el instalador lo puede agregar (se marca solo si tienes Lightroom Classic). En la ventana **Exportar**, en **Acciones de posprocesamiento**, agrega **Quitar la marca de IA (Tigrito)** y elige el nivel: cada foto sale limpia al exportar, sin un paso extra. Para Mac o la versión portable está suelto en [`tigrito-lightroom.zip`](https://github.com/OberonRey/Tigrito/releases/latest/download/tigrito-lightroom.zip) (Archivo → Administrador de plugins → Añadir).
- **En el celular:** la web se puede instalar como app en Android (Chrome → Instalar app) y luego enviar fotos a Tigrito desde el menú **Compartir** de la galería. En iPhone, abre la web en Safari, elige tus fotos y, al terminar, toca **Compartir** para guardarlas en Fotos o mandarlas a Instagram.
- **Modo sin ventana**, para usarlo desde otros programas o scripts: `tigrito --limpiar [--nivel 0|1|2] [--reemplazar] archivo…` (devuelve 0 si todo salió bien y 1 si algún archivo falló).
- Recuerda dónde guardar y si la limpieza de privacidad está activada.

## Uso

1. Abre Tigrito.
2. Arrastra fotos o carpetas a la ventana, o usa **Agregar fotos** / **Agregar carpeta**. También puedes soltar las fotos encima del icono de la app o usar "Abrir con".
3. Haz clic en una foto para ver sus detalles.
4. Elige dónde guardar (**Guardar en**):
   - **Subcarpeta «sin-ia»** (recomendado): los originales no se tocan.
   - **Reemplazar originales.**
5. Elige qué quitar (**Quitar**). Pasa el ratón por cada opción para ver qué hace.
6. Pulsa **Quitar marca** / **Limpiar**.

Solo se guardan las fotos que tenían algo que quitar. Al agregar una carpeta no se revisan sus subcarpetas.

### Descargas

| Sistema | Archivo |
|---|---|
| Windows (instalador) | [`tigrito-windows-setup.exe`](https://github.com/OberonRey/Tigrito/releases/latest/download/tigrito-windows-setup.exe) |
| Windows (portable) | [`tigrito-windows-portable.exe`](https://github.com/OberonRey/Tigrito/releases/latest/download/tigrito-windows-portable.exe) |
| macOS (Apple Silicon e Intel) | [`tigrito-macos.zip`](https://github.com/OberonRey/Tigrito/releases/latest/download/tigrito-macos.zip) |
| Linux | [`tigrito-linux-x64.tar.gz`](https://github.com/OberonRey/Tigrito/releases/latest/download/tigrito-linux-x64.tar.gz) |

El instalador se instala solo para tu usuario (no pide permisos de administrador), agrega Tigrito al menú Inicio y puede agregar **Limpiar con Tigrito** al clic derecho de fotos y carpetas, y el plugin para Lightroom Classic. Se desinstala desde Configuración de Windows → Aplicaciones.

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
| MP4/MOV | caja `uuid` | caja `uuid` o `moov/udta/XMP_` | — (ubicación en `©xyz` y en las claves de QuickTime) |

Tigrito borra los bloques C2PA, quita `DigitalSourceType` del XMP solo si su valor indica IA (`trainedAlgorithmicMedia`, `compositeWithTrainedAlgorithmicMedia`, `algorithmicMedia`, `compositeSynthetic`) y, con la limpieza de privacidad, quita las entradas de GPS, número de serie y autor del EXIF y del XMP.

En HEIC/AVIF y en los videos los datos se referencian por posición, así que no se mueve nada: la caja C2PA se convierte en una caja `free` llena de ceros, y el XMP, el EXIF y la ubicación se limpian en su sitio, con el mismo largo. En los videos, la limpieza profunda convierte además en relleno las cajas de metadatos `udta` y `meta`.

Después de limpiar, Tigrito verifica el resultado: lo vuelve a analizar, comprueba que no queda nada y que los datos de imagen son idénticos. Si algo no cuadra, no guarda nada. Escribe primero un archivo temporal y lo renombra al final, para que una foto nunca quede a medias.

El aviso de versión nueva hace una sola consulta a la API de GitHub al abrir la app (se puede desactivar en la configuración). Ningún dato de tus fotos sale de tu computador.

## Código

| Archivo | Qué hace |
|---|---|
| [`nucleo/`](nucleo) | La biblioteca central (análisis y limpieza): un módulo por formato, más XMP, EXIF y C2PA. La usan la app de escritorio y la versión web |
| [`web/`](web) | La web y la versión para el navegador (`web/wasm`, el núcleo compilado a WebAssembly) |
| [`src/main.rs`](src/main.rs) | La ventana, hecha con [egui](https://github.com/emilk/egui) |
| [`src/vista.rs`](src/vista.rs) | Vistas previas (los JPEG se decodifican reducidos) |
| [`src/textos.rs`](src/textos.rs) | Textos de la interfaz en seis idiomas |
| [`src/actualizacion.rs`](src/actualizacion.rs) | Aviso de versión nueva |
| [`lightroom/`](lightroom) | El plugin para Lightroom Classic (Lua) |
| [`tienda/`](tienda) | El paquete MSIX para la Microsoft Store |
| [`winget/`](winget) | Genera los manifiestos para `winget` |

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
TIGRITO_FOTOS=/ruta/a/fotos cargo test --release -p tigrito-nucleo -- --ignored --nocapture
```

## Límites

- Algunas cámaras guardan también el número de serie dentro de su bloque privado *MakerNote*; ese no se quita.
- Quita las marcas que se leen en los metadatos. Meta también puede usar otros métodos para detectar contenido generado por IA.
- Si vuelves a exportar la foto desde Photoshop con Content Credentials activadas, la marca vuelve a aparecer.
- Úsalo con responsabilidad: está pensado para fotos reales con retoques pequeños, no para hacer pasar imágenes generadas por IA como fotos reales.

## Política de privacidad

Tigrito funciona entero en tu computador: tus fotos y sus datos nunca salen de él. La única conexión a internet es el aviso opcional de versión nueva, que al abrir la app hace una sola consulta a la API de GitHub (`api.github.com`) para leer el número de la última versión. No envía ningún dato tuyo ni de tus fotos, y se puede desactivar en **Configuración → Avisar de versiones nuevas**.

## Política de firma de código

**Por ahora, las versiones para Windows no están firmadas.** Se solicitó la firma gratuita del programa de código abierto de [SignPath Foundation](https://signpath.org/). Si se aprueba, las versiones se firmarán con esta política: *firma de código gratuita proporcionada por [SignPath.io](https://about.signpath.io/), certificado de [SignPath Foundation](https://signpath.org/)*.

- **Autores y revisores:** [Nicolas Matias Fuentes Hernandez](https://github.com/OberonRey)
- **Aprobadores:** [Nicolas Matias Fuentes Hernandez](https://github.com/OberonRey)
- Cada versión la compila GitHub Actions a partir del código público de este repositorio, y cada solicitud de firma se aprobará a mano.
- Solo se firmarán el ejecutable y el instalador de Tigrito.

## Licencia

[MIT](LICENSE) © Nicolas Matias Fuentes Hernandez

La tipografía Manrope es © The Manrope Project Authors, con licencia [SIL Open Font License](assets/fuentes/OFL.txt).

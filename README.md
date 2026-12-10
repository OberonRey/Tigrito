# Tigrito

**Tigrito** es una aplicación de escritorio, escrita en Rust, que quita de tus fotos JPG los metadatos que hacen que Instagram (y otras redes de Meta) les pongan la etiqueta **"Información de IA"**.

Cuando editas en Photoshop o Lightroom con herramientas generativas (Relleno generativo, Eliminar generativo, Firefly), Adobe guarda en el archivo:

- **Content Credentials (C2PA):** un manifiesto firmado que dice que la foto se editó con IA.
- **`DigitalSourceType` de IPTC en el XMP:** un campo con valores como `compositeWithTrainedAlgorithmicMedia`.

Esta app quita esas dos marcas. **No toca la imagen:** los datos de los píxeles se copian byte a byte, sin recomprimir, así que la calidad queda idéntica. El resto de los metadatos (EXIF, perfil de color, copyright) se mantiene.

## Uso

1. Abre `tigrito.exe`.
2. Arrastra fotos o carpetas a la ventana, o usa **Agregar fotos…** / **Agregar carpeta…**.
3. La lista muestra qué fotos están limpias y cuáles tienen marca de IA.
4. Elige dónde guardar:
   - **En una subcarpeta `sin-ia`** (recomendado): los originales no se tocan.
   - **Reemplazando los originales.**
5. Pulsa **Quitar marcas de IA**.

Solo se guardan las fotos que tenían marca. Al agregar una carpeta no se revisan sus subcarpetas.

## Cómo funciona

Un JPEG es una lista de segmentos (metadatos) seguida de los datos de imagen comprimidos. La app:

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

## Licencia

[MIT](LICENSE)

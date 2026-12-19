// Tigrito en el navegador: usa el núcleo de la app compilado a WebAssembly.
// Las fotos se leen y se limpian en este dispositivo; no se envían a ningún sitio.
import iniciar, { analizar, limpiar } from "./wasm/tigrito_web.js";

const $ = (id) => document.getElementById(id);
const es = () => document.documentElement.lang === "es";
const t = (textoEs, textoEn) => (es() ? textoEs : textoEn);
const fotos = (n) => t(n === 1 ? "1 foto" : `${n} fotos`, n === 1 ? "1 photo" : `${n} photos`);

const NIVELES = [
  {
    es: "Solo la marca de IA", en: "Only the AI mark",
    ayudaEs: "Quita las Content Credentials (C2PA) y la marca DigitalSourceType. Todo lo demás (cámara, fecha, ubicación, copyright) queda igual.",
    ayudaEn: "Removes Content Credentials (C2PA) and the DigitalSourceType mark. Everything else (camera, date, location, copyright) stays the same.",
  },
  {
    es: "Marca de IA y datos privados", en: "AI mark and private data",
    ayudaEs: "Además, borra la ubicación GPS (también ciudad y país), los números de serie de la cámara y del objetivo, y el nombre del autor.",
    ayudaEn: "Also removes the GPS location (including city and country), the camera and lens serial numbers, and the author's name.",
  },
  {
    es: "Limpieza profunda (todos los metadatos)", en: "Deep clean (all metadata)",
    ayudaEs: "Borra todos los metadatos: EXIF, XMP, IPTC, comentarios y C2PA. Solo se conservan el perfil de color y la orientación. Las fotos HDR quedan como fotos normales.",
    ayudaEn: "Removes all metadata: EXIF, XMP, IPTC, comments and C2PA. Only the color profile and orientation are kept. HDR photos become standard photos.",
  },
];

const ERRORES = {
  no_soportado: ["Formato no soportado", "Unsupported format"],
  danado: ["Archivo dañado", "Damaged file"],
  verificacion: ["La verificación falló", "Verification failed"],
};

const TIPOS = { JPEG: "image/jpeg", PNG: "image/png", WebP: "image/webp", HEIF: "image/heic" };

/** @type {{nombre:string, datos:Uint8Array, url:string, a:any, limpia:Uint8Array|null, error:string|null}[]} */
let lista = [];
let listo = false;

function nivel() {
  return Number($("nivel").value || 0);
}

function pendiente(f) {
  return f.a && f.a.ok && !f.limpia && f.a.necesita[nivel()];
}

function textoError(codigo) {
  const e = ERRORES[codigo] || ["Error", "Error"];
  return t(e[0], e[1]);
}

/** Qué se encontró en la foto, en una línea. */
function detalle(a) {
  if (!a.ok) return "";
  const partes = [];
  if (a.bloques_c2pa > 0) {
    let c = t(`Content Credentials · ${a.ediciones} ${a.ediciones === 1 ? "edición" : "ediciones"}`,
              `Content Credentials · ${a.ediciones} ${a.ediciones === 1 ? "edit" : "edits"}`);
    if (a.herramientas.length) c += ` · ${a.herramientas.join(", ")}`;
    partes.push(c);
  }
  if (a.xmp_ia) partes.push(t("marca IA en XMP", "AI mark in XMP"));
  const p = [];
  if (a.privados.gps) p.push("GPS");
  if (a.privados.serie) p.push(t("n.º de serie", "serial no."));
  if (a.privados.autor) p.push(t("autor", "author"));
  if (p.length) partes.push(p.join(" · "));
  if (!partes.length && a.metadatos.length) partes.push(a.metadatos.join(" · "));
  const pistas = a.pistas.filter((x) => x.campo !== "dcterms:provenance");
  if (pistas.length) partes.push(pistas.map((x) => `${x.campo}: ${x.valor}`).join(" · "));
  return `${a.formato} · ${partes.join(" — ") || t("sin metadatos", "no metadata")}`;
}

function render() {
  // Menú de niveles (se rehace al cambiar de idioma).
  const sel = $("nivel");
  const actual = sel.value || "0";
  sel.innerHTML = NIVELES.map((n, i) => `<option value="${i}">${es() ? n.es : n.en}</option>`).join("");
  sel.value = actual;
  const n = NIVELES[nivel()];
  $("explicacion").textContent = es() ? n.ayudaEs : n.ayudaEn;

  $("cargando").classList.toggle("oculto", listo);
  $("resumen").classList.toggle("oculto", lista.length === 0);
  if (!lista.length) return;

  const total = lista.length;
  const conMarca = lista.filter((f) => f.a && f.a.ok && f.a.marca && !f.limpia).length;
  const pendientes = lista.filter(pendiente).length;
  const limpias = lista.filter((f) => f.limpia).length;
  const errores = lista.filter((f) => f.error || (f.a && !f.a.ok)).length;

  let titular, sub;
  if (conMarca > 0) {
    titular = t(`${conMarca} de ${fotos(total)} ${conMarca === 1 ? "tiene" : "tienen"} marca de IA`,
                `${conMarca} of ${fotos(total)} ${conMarca === 1 ? "has" : "have"} an AI mark`);
    sub = t("Instagram les pondría la etiqueta «Información de IA».", "Instagram would label them “AI info”.");
  } else if (pendientes > 0) {
    titular = t(`${pendientes} de ${fotos(total)} con datos que quitar`, `${pendientes} of ${fotos(total)} with data to remove`);
    sub = t("Ninguna tiene marca de IA, pero tienen otros metadatos según el nivel elegido.", "None has an AI mark, but they have other metadata for the chosen level.");
  } else if (limpias > 0) {
    titular = t(`Listo: ${fotos(limpias)} ${limpias === 1 ? "limpia" : "limpias"}`, `Done: ${fotos(limpias)} cleaned`);
    sub = t("Descárgalas y súbelas a Instagram.", "Download them and upload them to Instagram.");
  } else {
    titular = t("Ninguna foto tiene marca de IA", "No photo has an AI mark");
    sub = t("Puedes subirlas tal cual.", "You can upload them as they are.");
  }
  if (errores) sub += t(` · ${fotos(errores)} no se pudieron leer.`, ` · ${fotos(errores)} couldn't be read.`);
  const conPistas = lista.filter((f) => f.a && f.a.ok && f.a.pistas.some((x) => x.campo !== "dcterms:provenance")).length;
  if (conPistas && nivel() < 2 && !limpias) {
    sub += t(` ${fotos(conPistas)} ${conPistas === 1 ? "tiene" : "tienen"} además el nombre de un generador de IA en los metadatos; la limpieza profunda lo quita.`,
             ` ${fotos(conPistas)} also ${conPistas === 1 ? "has" : "have"} an AI generator's name in the metadata; deep clean removes it.`);
  }
  $("titular").textContent = titular;
  $("subtitulo").textContent = sub;

  $("lista").innerHTML = "";
  lista.forEach((f, i) => {
    const li = document.createElement("li");
    const img = document.createElement("img");
    img.className = "miniatura";
    img.alt = "";
    img.src = f.url;
    img.onerror = () => { img.removeAttribute("src"); };
    const nombre = document.createElement("div");
    nombre.className = "nombre";
    nombre.textContent = f.nombre;
    const sub = document.createElement("span");
    sub.className = "detalle";
    sub.textContent = f.a ? (f.a.ok ? detalle(f.a) : textoError(f.a.error)) : t("Revisando…", "Checking…");
    nombre.appendChild(sub);
    const estado = document.createElement("span");
    if (f.error) {
      estado.className = "estado error";
      estado.textContent = textoError(f.error);
    } else if (f.limpia) {
      estado.className = "estado limpia";
      estado.textContent = t("✓ limpia", "✓ clean");
    } else if (f.a && !f.a.ok) {
      estado.className = "estado error";
      estado.textContent = t("no se pudo leer", "couldn't read");
    } else if (pendiente(f)) {
      estado.className = "estado marca";
      estado.textContent = f.a.marca ? t("marca de IA", "AI mark") : t("datos que quitar", "data to remove");
    } else if (f.a && f.a.ok && f.a.pistas.some((x) => x.campo !== "dcterms:provenance")) {
      estado.className = "estado marca";
      estado.textContent = t("pistas de IA", "AI clues");
    } else {
      estado.className = "estado nada";
      estado.textContent = t("sin marca", "no mark");
    }
    li.append(img, nombre, estado);
    if (f.limpia) {
      const a = document.createElement("a");
      a.textContent = t("Descargar", "Download");
      a.href = "#";
      a.addEventListener("click", (ev) => { ev.preventDefault(); descargar(f); });
      li.appendChild(a);
    }
    $("lista").appendChild(li);
    void i;
  });

  const boton = $("limpiar");
  boton.textContent = pendientes
    ? (nivel() === 0 ? t(`Quitar marca de ${fotos(pendientes)}`, `Remove mark from ${fotos(pendientes)}`)
                     : t(`Limpiar ${fotos(pendientes)}`, `Clean ${fotos(pendientes)}`))
    : t("Nada que quitar", "Nothing to remove");
  boton.disabled = pendientes === 0;
  const zip = $("zip");
  zip.classList.toggle("oculto", limpias < 2);
  zip.textContent = t(`Descargar todas (.zip, ${fotos(limpias)})`, `Download all (.zip, ${fotos(limpias)})`);
}

async function agregar(archivos) {
  for (const archivo of archivos) {
    const f = { nombre: archivo.name, datos: null, url: URL.createObjectURL(archivo), a: null, limpia: null, error: null };
    lista.push(f);
    render();
    f.datos = new Uint8Array(await archivo.arrayBuffer());
    try {
      f.a = JSON.parse(analizar(f.datos));
    } catch (e) {
      f.a = { ok: false, error: "danado" };
    }
    render();
  }
}

function limpiarTodo() {
  const n = nivel();
  for (const f of lista.filter(pendiente)) {
    try {
      f.limpia = limpiar(f.datos, n);
    } catch (e) {
      f.error = String(e && e.message ? e.message : e);
    }
  }
  render();
}

function descargar(f) {
  const tipo = TIPOS[f.a.formato] || "application/octet-stream";
  const url = URL.createObjectURL(new Blob([f.limpia], { type: tipo }));
  const a = document.createElement("a");
  a.href = url;
  a.download = f.nombre;
  document.body.appendChild(a);
  a.click();
  a.remove();
  setTimeout(() => URL.revokeObjectURL(url), 10000);
}

// --- ZIP sin compresión (las fotos ya están comprimidas) ---
const TABLA_CRC = (() => {
  const t = new Uint32Array(256);
  for (let n = 0; n < 256; n++) {
    let c = n;
    for (let k = 0; k < 8; k++) c = c & 1 ? 0xedb88320 ^ (c >>> 1) : c >>> 1;
    t[n] = c >>> 0;
  }
  return t;
})();

function crc32(datos) {
  let c = 0xffffffff;
  for (let i = 0; i < datos.length; i++) c = TABLA_CRC[(c ^ datos[i]) & 0xff] ^ (c >>> 8);
  return (c ^ 0xffffffff) >>> 0;
}

function zip(archivos) {
  const partes = [];
  const central = [];
  let desplazamiento = 0;
  const usados = new Set();
  for (const { nombre, datos } of archivos) {
    let n = nombre;
    for (let i = 2; usados.has(n); i++) n = nombre.replace(/(\.[^.]*)?$/, ` (${i})$1`);
    usados.add(n);
    const bytesNombre = new TextEncoder().encode(n);
    const crc = crc32(datos);
    const local = new DataView(new ArrayBuffer(30));
    local.setUint32(0, 0x04034b50, true);
    local.setUint16(4, 20, true);
    local.setUint16(6, 0x0800, true); // nombres en UTF-8
    local.setUint32(14, crc, true);
    local.setUint32(18, datos.length, true);
    local.setUint32(22, datos.length, true);
    local.setUint16(26, bytesNombre.length, true);
    partes.push(local, bytesNombre, datos);
    const c = new DataView(new ArrayBuffer(46));
    c.setUint32(0, 0x02014b50, true);
    c.setUint16(4, 20, true);
    c.setUint16(6, 20, true);
    c.setUint16(8, 0x0800, true);
    c.setUint32(16, crc, true);
    c.setUint32(20, datos.length, true);
    c.setUint32(24, datos.length, true);
    c.setUint16(28, bytesNombre.length, true);
    c.setUint32(42, desplazamiento, true);
    central.push(c, bytesNombre);
    desplazamiento += 30 + bytesNombre.length + datos.length;
  }
  const tamCentral = central.reduce((s, p) => s + p.byteLength, 0);
  const fin = new DataView(new ArrayBuffer(22));
  fin.setUint32(0, 0x06054b50, true);
  fin.setUint16(8, archivos.length, true);
  fin.setUint16(10, archivos.length, true);
  fin.setUint32(12, tamCentral, true);
  fin.setUint32(16, desplazamiento, true);
  return new Blob([...partes, ...central, fin], { type: "application/zip" });
}

function descargarZip() {
  const archivos = lista.filter((f) => f.limpia).map((f) => ({ nombre: f.nombre, datos: f.limpia }));
  const url = URL.createObjectURL(zip(archivos));
  const a = document.createElement("a");
  a.href = url;
  a.download = t("tigrito-fotos-limpias.zip", "tigrito-clean-photos.zip");
  document.body.appendChild(a);
  a.click();
  a.remove();
  setTimeout(() => URL.revokeObjectURL(url), 10000);
}

// --- Eventos ---
const zona = $("zona");
zona.addEventListener("dragover", (e) => { e.preventDefault(); zona.classList.add("encima"); });
zona.addEventListener("dragleave", () => zona.classList.remove("encima"));
zona.addEventListener("drop", (e) => {
  e.preventDefault();
  zona.classList.remove("encima");
  if (listo) agregar([...e.dataTransfer.files]);
});
$("archivos").addEventListener("change", (e) => {
  if (listo) agregar([...e.target.files]);
  e.target.value = "";
});
$("nivel").addEventListener("change", render);
$("limpiar").addEventListener("click", limpiarTodo);
$("zip").addEventListener("click", descargarZip);
$("vaciar").addEventListener("click", () => {
  lista.forEach((f) => URL.revokeObjectURL(f.url));
  lista = [];
  render();
});
document.querySelectorAll(".idiomas button").forEach((b) => b.addEventListener("click", () => setTimeout(render)));

render();
await iniciar();
listo = true;
render();

// Para las pruebas automáticas.
window.tigrito = { agregar, limpiarTodo, lista: () => lista, zip, crc32 };

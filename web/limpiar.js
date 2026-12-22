// Tigrito en el navegador: usa el núcleo de la app compilado a WebAssembly.
// Las fotos se leen y se limpian en este dispositivo; no se envían a ningún sitio.
import iniciar, { analizar, limpiar } from "./wasm/tigrito_web.js";

const $ = (id) => document.getElementById(id);
const tr = (...a) => window.i18n.tr(...a);
const fotos = (n) => window.i18n.fotos(n);
const plural = (uno, varios, n, vars = {}) => (n === 1 ? tr(uno, vars) : tr(varios, { n, ...vars }));

const TIPOS = { JPEG: "image/jpeg", PNG: "image/png", WebP: "image/webp", HEIF: "image/heic", MP4: "video/mp4", MOV: "video/quicktime" };

/** Más que esto no cabe con holgura en la memoria del navegador (WebAssembly). */
const MAX_NAVEGADOR = 1.5 * 1024 ** 3;

const esVideo = (nombre) => /\.(mp4|mov|m4v)$/i.test(nombre);

/** El archivo limpio, listo para descargar o compartir. */
const archivoLimpio = (f) => new File([f.limpia], f.nombre, { type: TIPOS[f.a.formato] || "application/octet-stream" });

/** ¿El navegador puede compartir estos archivos (iPhone, Android)? */
function puedeCompartir(archivos) {
  try {
    return !!(navigator.canShare && navigator.canShare({ files: archivos }));
  } catch (e) {
    return false;
  }
}

async function compartir(fs) {
  try {
    await navigator.share({ files: fs.map(archivoLimpio) });
  } catch (e) {
    // Cancelado por la persona o no permitido: no hay nada que hacer.
  }
}

/** @type {{nombre:string, datos:Uint8Array, url:string, a:any, limpia:Uint8Array|null, despues:any, verificada:boolean, error:string|null}[]} */
let lista = [];
let listo = false;

function nivel() {
  return Number($("nivel").value || 0);
}

function pendiente(f) {
  // Si ya está limpia, cuenta lo que le queda: se puede repetir con un nivel mayor.
  const a = f.limpia ? f.despues : f.a;
  return !!(a && a.ok && a.necesita[nivel()]);
}

/** Limpia con el nivel elegido: lista para descargar o compartir. */
const paraBajar = (f) => !!f.limpia && !pendiente(f);

function textoError(codigo) {
  const c = { no_soportado: "err_no_soportado", danado: "err_danado", verificacion: "err_verificacion", grande: "err_grande" }[codigo];
  return c ? tr(c) : String(codigo || "Error");
}

const conPistas = (a) => a && a.ok && a.pistas.some((x) => x.campo !== "dcterms:provenance");

/** Qué se encontró en la foto, en una línea. */
function detalle(a) {
  if (!a.ok) return "";
  const partes = [];
  if (a.bloques_c2pa > 0) {
    let c = `Content Credentials · ${plural("edicion_1", "ediciones_n", a.ediciones)}`;
    if (a.herramientas.length) c += ` · ${a.herramientas.join(", ")}`;
    partes.push(c);
  }
  if (a.xmp_ia) partes.push(tr("marca_xmp"));
  const p = [];
  if (a.privados.gps) p.push("GPS");
  if (a.privados.serie) p.push(tr("serie"));
  if (a.privados.autor) p.push(tr("autor"));
  if (p.length) partes.push(p.join(" · "));
  if (!partes.length && a.metadatos.length) partes.push(a.metadatos.join(" · "));
  const pistas = a.pistas.filter((x) => x.campo !== "dcterms:provenance");
  if (pistas.length) partes.push(pistas.map((x) => `${x.campo}: ${x.valor}`).join(" · "));
  return `${a.formato} · ${partes.join(" — ") || tr("sin_metadatos")}`;
}

function render() {
  // Menú de niveles (se rehace al cambiar de idioma).
  const sel = $("nivel");
  const actual = sel.value || "0";
  sel.innerHTML = [0, 1, 2].map((i) => `<option value="${i}">${tr("nivel_" + i)}</option>`).join("");
  sel.value = actual;
  $("explicacion").textContent = tr(`nivel_${nivel()}_ayuda`);

  $("cargando").classList.toggle("oculto", listo);
  $("resumen").classList.toggle("oculto", lista.length === 0);
  if (!lista.length) return;

  const total = lista.length;
  const conMarca = lista.filter((f) => f.a && f.a.ok && f.a.marca && !f.limpia).length;
  const pendientes = lista.filter(pendiente).length;
  const limpias = lista.filter(paraBajar).length;
  const errores = lista.filter((f) => f.error || (f.a && !f.a.ok)).length;
  const vars = { total: fotos(total) };

  let titular, sub;
  if (conMarca > 0) {
    titular = tr(conMarca === 1 ? "t_marca_1" : "t_marca_n", { k: conMarca, ...vars });
    sub = tr("s_marca");
  } else if (pendientes > 0) {
    titular = tr("t_datos", { k: pendientes, ...vars });
    sub = tr("s_datos");
  } else if (limpias > 0) {
    titular = plural("t_listo_1", "t_listo_n", limpias);
    sub = tr("s_listo");
  } else {
    titular = tr("t_ninguna");
    sub = tr("s_ninguna");
  }
  if (errores) sub += tr("s_errores", { fotos: fotos(errores) });
  const pistas = lista.filter((f) => conPistas(f.a)).length;
  if (pistas && nivel() < 2 && !limpias) sub += tr("s_pistas", { fotos: fotos(pistas) });
  $("titular").textContent = titular;
  $("subtitulo").textContent = sub;

  $("lista").innerHTML = "";
  for (const f of lista) {
    const li = document.createElement("li");
    let img;
    if (esVideo(f.nombre)) {
      img = document.createElement("span");
      img.className = "miniatura video";
      img.textContent = "▶";
    } else {
      img = document.createElement("img");
      img.className = "miniatura";
      img.alt = "";
      img.src = f.url;
      img.onerror = () => { img.removeAttribute("src"); };
    }
    const nombre = document.createElement("div");
    nombre.className = "nombre";
    nombre.textContent = f.nombre;
    const linea = document.createElement("span");
    linea.className = "detalle";
    linea.textContent = f.a ? (f.a.ok ? detalle(f.a) : textoError(f.a.error)) : tr("revisando");
    nombre.appendChild(linea);
    const estado = document.createElement("span");
    if (f.error) {
      estado.className = "estado error";
      estado.textContent = textoError(f.error);
    } else if (paraBajar(f)) {
      estado.className = f.verificada ? "estado limpia" : "estado marca";
      estado.textContent = f.verificada ? tr("e_limpia") : tr("e_no_verificada");
    } else if (f.a && !f.a.ok) {
      estado.className = "estado error";
      estado.textContent = tr("e_no_leida");
    } else if (pendiente(f)) {
      estado.className = "estado marca";
      estado.textContent = f.a.marca && !f.limpia ? tr("e_marca") : tr("e_datos");
    } else if (conPistas(f.a)) {
      estado.className = "estado marca";
      estado.textContent = tr("e_pistas");
    } else {
      estado.className = "estado nada";
      estado.textContent = tr("e_sin_marca");
    }
    li.append(img, nombre, estado);
    if (paraBajar(f)) {
      const a = document.createElement("a");
      a.textContent = tr("descargar");
      a.href = "#";
      a.addEventListener("click", (ev) => { ev.preventDefault(); descargar(f); });
      li.appendChild(a);
      if (puedeCompartir([archivoLimpio(f)])) {
        const c = document.createElement("a");
        c.textContent = tr("compartir");
        c.href = "#";
        c.addEventListener("click", (ev) => { ev.preventDefault(); compartir([f]); });
        li.appendChild(c);
      }
    }
    $("lista").appendChild(li);
  }

  const boton = $("limpiar");
  boton.textContent = pendientes ? tr(nivel() === 0 ? "b_marca" : "b_limpiar", { fotos: fotos(pendientes) }) : tr("b_nada");
  boton.disabled = pendientes === 0;
  const zip = $("zip");
  zip.classList.toggle("oculto", limpias < 2);
  zip.textContent = tr("b_zip", { fotos: fotos(limpias) });
  const hechas = lista.filter(paraBajar);
  const botonCompartir = $("compartir");
  botonCompartir.classList.toggle("oculto", hechas.length < 2 || !puedeCompartir(hechas.map(archivoLimpio)));
  botonCompartir.textContent = tr("b_compartir", { fotos: fotos(hechas.length) });
}

async function agregar(archivos) {
  const nuevas = [];
  for (const archivo of archivos) {
    const f = { nombre: archivo.name, datos: null, url: URL.createObjectURL(archivo), a: null, limpia: null, despues: null, verificada: false, error: null };
    lista.push(f);
    nuevas.push(f);
    render();
    if (archivo.size > MAX_NAVEGADOR) {
      f.a = { ok: false, error: "grande" };
      render();
      continue;
    }
    f.datos = new Uint8Array(await archivo.arrayBuffer());
    try {
      f.a = JSON.parse(analizar(f.datos));
    } catch (e) {
      f.a = { ok: false, error: "danado" };
    }
    render();
  }
  // Modo un clic: limpiar y descargar en cuanto se sueltan.
  if ($("auto").checked) {
    const hechas = limpiarTodo(nuevas);
    if (hechas.length === 1) descargar(hechas[0]);
    else if (hechas.length > 1) descargarZip(hechas);
  }
  return nuevas;
}

/** Limpia las fotos pendientes y comprueba cada resultado volviendo a analizarlo. */
function limpiarTodo(cuales = lista) {
  const n = nivel();
  const hechas = [];
  for (const f of cuales.filter(pendiente)) {
    try {
      f.limpia = limpiar(f.datos, n);
      f.despues = JSON.parse(analizar(f.limpia));
      f.verificada = f.despues.ok && !f.despues.marca && !f.despues.necesita[n];
      f.error = null;
      hechas.push(f);
    } catch (e) {
      f.error = String(e && e.message ? e.message : e);
    }
  }
  render();
  return hechas;
}

function descargar(f) {
  bajar(archivoLimpio(f), f.nombre);
}

function bajar(blob, nombre) {
  const url = URL.createObjectURL(blob);
  const a = document.createElement("a");
  a.href = url;
  a.download = nombre;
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


function descargarZip(cuales) {
  const archivos = (cuales || lista.filter(paraBajar)).map((f) => ({ nombre: f.nombre, datos: f.limpia }));
  bajar(zip(archivos), tr("zip_nombre"));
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
$("limpiar").addEventListener("click", () => limpiarTodo());
$("zip").addEventListener("click", () => descargarZip());
$("compartir").addEventListener("click", () => compartir(lista.filter(paraBajar)));
$("vaciar").addEventListener("click", () => {
  lista.forEach((f) => URL.revokeObjectURL(f.url));
  lista = [];
  render();
});
const auto = $("auto");
auto.checked = localStorage.getItem("auto") === "1";
auto.addEventListener("change", () => localStorage.setItem("auto", auto.checked ? "1" : "0"));
document.addEventListener("idioma", render);

/** Fotos que llegaron desde el menú Compartir del celular (las guarda sw.js). */
async function recibirCompartidas() {
  if (!new URLSearchParams(location.search).has("compartido") || !("caches" in window)) return;
  const cache = await caches.open("tigrito-compartidos");
  const archivos = [];
  for (const pedido of await cache.keys()) {
    const respuesta = await cache.match(pedido);
    const nombre = decodeURIComponent(respuesta.headers.get("X-Nombre") || "foto.jpg");
    archivos.push(new File([await respuesta.blob()], nombre, { type: respuesta.headers.get("Content-Type") || "" }));
    await cache.delete(pedido);
  }
  history.replaceState(null, "", location.pathname);
  if (archivos.length) {
    await agregar(archivos);
    $("resumen").scrollIntoView({ block: "start" });
  }
}

render();
await iniciar();
listo = true;
render();
await recibirCompartidas();

// Para las pruebas automáticas.
window.tigrito = { agregar, limpiarTodo, lista: () => lista, zip, crc32, puedeCompartir };

// Service worker de Tigrito: permite instalar la web como app, usarla sin
// conexión y recibir fotos desde el menú Compartir de Android.
// Las fotos compartidas se guardan solo en este dispositivo, el tiempo justo
// para que la página las lea (después se borran).
const VERSION = "tigrito-v11";
const BASE = [
  "./", "index.html", "estilo.css", "i18n.js", "limpiar.js", "manifest.webmanifest",
  "wasm/tigrito_web.js", "wasm/tigrito_web_bg.wasm", "icono.png", "icono-256.png",
  "icono-192.png", "icono-512.png", "Manrope-Variable.ttf",
];

self.addEventListener("install", (e) => {
  e.waitUntil(caches.open(VERSION).then((c) => c.addAll(BASE)).then(() => self.skipWaiting()));
});

self.addEventListener("activate", (e) => {
  e.waitUntil(
    caches.keys()
      .then((claves) => Promise.all(claves.filter((k) => k !== VERSION && k !== "tigrito-compartidos").map((k) => caches.delete(k))))
      .then(() => self.clients.claim())
  );
});

self.addEventListener("fetch", (e) => {
  const url = new URL(e.request.url);
  if (e.request.method === "POST" && url.pathname.endsWith("/compartir")) {
    e.respondWith(recibir(e.request));
    return;
  }
  if (e.request.method !== "GET" || url.origin !== location.origin) return;
  // Primero la red (para estar siempre al día); sin conexión, la copia guardada.
  e.respondWith(
    fetch(e.request)
      .then((r) => {
        if (r.ok) {
          const copia = r.clone();
          caches.open(VERSION).then((c) => c.put(e.request, copia));
        }
        return r;
      })
      .catch(() => caches.match(e.request, { ignoreSearch: true }))
  );
});

async function recibir(pedido) {
  const datos = await pedido.formData();
  const cache = await caches.open("tigrito-compartidos");
  let i = 0;
  for (const archivo of datos.getAll("fotos")) {
    if (!(archivo instanceof File)) continue;
    await cache.put(
      `./compartido/${Date.now()}-${i++}`,
      new Response(archivo, { headers: { "Content-Type": archivo.type, "X-Nombre": encodeURIComponent(archivo.name) } })
    );
  }
  return Response.redirect("./?compartido=1", 303);
}

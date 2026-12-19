// Idioma: el guardado, o el del navegador (español si empieza por "es").
const guardado = localStorage.getItem("idioma");
// Las páginas de ayuda existen en español e inglés: cualquier otro idioma usa inglés.
const inicial = guardado ? (guardado === "es" ? "es" : "en") : ((navigator.language || "es").toLowerCase().startsWith("es") ? "es" : "en");
function ponerIdioma(idioma) {
  document.documentElement.lang = idioma;
  document.querySelectorAll(".idiomas button").forEach(b => b.setAttribute("aria-pressed", b.dataset.idioma === idioma));
  const titulo = document.documentElement.dataset["titulo" + (idioma === "es" ? "Es" : "En")];
  if (titulo) document.title = titulo;
}
document.querySelectorAll(".idiomas button").forEach(b => b.addEventListener("click", () => {
  localStorage.setItem("idioma", b.dataset.idioma);
  ponerIdioma(b.dataset.idioma);
}));
ponerIdioma(inicial);

// Aplica el tema guardado antes de que cargue React, para evitar el destello
// blanco al abrir en modo oscuro. Archivo aparte (no inline) para poder usar
// una Content-Security-Policy estricta (script-src 'self').
;(function () {
  try {
    var stored = localStorage.getItem('rp-theme')
    var dark = stored === 'dark' || (stored !== 'light' && matchMedia('(prefers-color-scheme: dark)').matches)
    document.documentElement.classList.toggle('dark', dark)
    document.documentElement.style.colorScheme = dark ? 'dark' : 'light'
  } catch {
    /* sin almacenamiento: tema claro */
  }
})()

/**
 * Enlace "Saltar al contenido": el primer elemento enfocable de la página.
 * Permite a quien navega con teclado o lector de pantalla saltarse la cabecera.
 * El destino debe tener `id="main"` y `tabIndex={-1}`.
 */
export function SkipLink() {
  return (
    <a
      href="#main"
      className="sr-only focus:not-sr-only focus:fixed focus:top-2 focus:left-2 focus:z-50 focus:rounded-md focus:bg-background focus:px-3 focus:py-2 focus:text-sm focus:font-medium focus:shadow-md focus:ring-[3px] focus:ring-ring/50"
    >
      Saltar al contenido
    </a>
  )
}

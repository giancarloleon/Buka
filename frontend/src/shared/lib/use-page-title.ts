import { useEffect } from 'react'

/**
 * Título de la pestaña por página: ayuda a orientarse con varias pestañas y lo
 * anuncian los lectores de pantalla al navegar. Sincronizar `document.title` con
 * el DOM es justo el caso de uso de un efecto.
 */
export function usePageTitle(title: string | undefined) {
  useEffect(() => {
    document.title = title ? `${title} · ReservaPro` : 'ReservaPro'
  }, [title])
}

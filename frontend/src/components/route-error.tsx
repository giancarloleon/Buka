import { isRouteErrorResponse, useRouteError } from 'react-router'
import { Button } from '@/components/ui/button'

/**
 * Pantalla para errores inesperados al cargar una ruta (p. ej. tras publicar una
 * versión nueva, un fragmento de código antiguo ya no existe). Nunca muestra
 * detalles técnicos al usuario.
 */
export function RouteError() {
  const error = useRouteError()
  const notFound = isRouteErrorResponse(error) && error.status === 404
  return (
    <main className="mx-auto flex min-h-svh max-w-md flex-col items-center justify-center gap-3 px-6 text-center">
      <h1 className="text-2xl font-semibold">{notFound ? 'Página no encontrada' : 'Algo ha fallado'}</h1>
      <p className="text-muted-foreground">
        {notFound
          ? 'La dirección no existe.'
          : 'No se pudo cargar esta página. Recárgala; si el problema sigue, vuelve a intentarlo en unos minutos.'}
      </p>
      <div className="flex gap-2">
        <Button onClick={() => window.location.reload()}>Recargar</Button>
        <Button variant="outline" asChild>
          <a href="/">Ir al inicio</a>
        </Button>
      </div>
    </main>
  )
}

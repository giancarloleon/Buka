import { Navigate, Outlet, useLocation } from 'react-router'
import { FullPageSpinner } from '@/components/full-page-spinner'
import { useMe } from '../api'

/**
 * Protege rutas del panel. Es solo UX: la seguridad real está en el backend,
 * que comprueba la sesión y los permisos en cada petición.
 */
export function RequireAuth() {
  const { data: me, isPending, isError } = useMe()
  const location = useLocation()

  if (isPending) return <FullPageSpinner />
  if (isError) {
    return (
      <div role="alert" className="grid min-h-svh place-items-center p-6 text-center text-muted-foreground">
        No se pudo conectar con el servidor. Recarga la página para reintentar.
      </div>
    )
  }
  if (!me) return <Navigate to="/login" replace state={{ from: location.pathname }} />
  return <Outlet />
}

/** Pantallas de acceso: si ya hay sesión, se va directo al panel. */
export function GuestOnly() {
  const { data: me, isPending } = useMe()
  if (isPending) return <FullPageSpinner />
  if (me) return <Navigate to="/app" replace />
  return <Outlet />
}

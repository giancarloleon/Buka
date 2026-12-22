import { Link } from 'react-router'
import { useCanManage } from '@/features/auth/api'
import { isPlanLimitError } from './api'

/**
 * Enlace a «Plan y facturación» para acompañar un error `plan_limit`. Los empleados
 * no ven esa página: a ellos se les pide que avisen a quien gestiona el negocio.
 */
export function PlanLimitLink({ error }: { error: unknown }) {
  const canManage = useCanManage()
  if (!isPlanLimitError(error)) return null
  return canManage ? (
    <Link to="/app/billing" className="text-sm font-medium text-primary underline-offset-4 hover:underline">
      Ver planes
    </Link>
  ) : (
    <p className="text-sm text-muted-foreground">Avisa al propietario o a un administrador del negocio.</p>
  )
}

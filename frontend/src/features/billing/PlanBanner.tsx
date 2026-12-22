import { Sparkles } from 'lucide-react'
import { Link } from 'react-router'
import { useCanManage } from '@/features/auth/api'
import { TRIAL_WARNING_DAYS, useBilling } from './api'

/**
 * Aviso del panel (solo propietario y administradores) cuando la prueba de Pro está
 * a punto de terminar o ya terminó.
 */
export function PlanBanner() {
  const canManage = useCanManage()
  const { data: billing } = useBilling(canManage)
  if (!canManage || !billing) return null

  let text: string
  if (billing.status === 'trialing' && (billing.trial_days_left ?? 0) <= TRIAL_WARNING_DAYS) {
    const days = billing.trial_days_left ?? 0
    text = `Tu prueba de Pro termina ${days === 1 ? 'mañana' : `en ${days} días`}. Después pasarás al plan Free; no se borra ningún dato.`
  } else if (billing.status === 'expired') {
    text = 'Tu periodo Pro terminó y ahora tienes los límites del plan Free. Tus datos siguen intactos.'
  } else {
    return null
  }

  return (
    <div role="status" className="border-b border-warning/40 bg-warning/15">
      <div className="mx-auto flex max-w-6xl flex-wrap items-center gap-x-4 gap-y-2 px-4 py-2.5 text-sm">
        <Sparkles aria-hidden="true" className="size-4 shrink-0" />
        <p className="min-w-0 flex-1">{text}</p>
        <Link to="/app/billing" className="font-medium text-primary underline-offset-4 hover:underline">
          Ver planes
        </Link>
      </div>
    </div>
  )
}

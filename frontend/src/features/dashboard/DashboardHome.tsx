import { CalendarDays } from 'lucide-react'
import { Link } from 'react-router'
import { useMe } from '@/features/auth/api'

/** Inicio del panel. Las métricas y el calendario llegan en la F3.6. */
export function DashboardHome() {
  const { data: me } = useMe()
  const firstName = me?.user.full_name.split(' ')[0]

  return (
    <div className="grid gap-6">
      <h1 className="text-2xl font-semibold tracking-tight">Hola, {firstName}</h1>
      <section className="grid place-items-center gap-3 rounded-xl border border-dashed bg-background px-6 py-16 text-center">
        <CalendarDays aria-hidden="true" className="size-10 text-muted-foreground" />
        <h2 className="font-medium">Aún no hay reservas</h2>
        <p className="max-w-sm text-sm text-muted-foreground">
          Pronto podrás configurar servicios, empleados y horarios para empezar a recibir reservas.
          Mientras tanto, revisa los datos de tu negocio.
        </p>
        <Link to="/app/settings" className="text-sm font-medium text-primary hover:underline">
          Ir a configuración
        </Link>
      </section>
    </div>
  )
}

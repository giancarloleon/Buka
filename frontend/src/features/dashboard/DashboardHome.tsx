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
          Prepara tu negocio para recibir reservas: define tus servicios, tu equipo y tu horario.
        </p>
        <div className="flex flex-wrap justify-center gap-4 text-sm font-medium">
          <Link to="/app/services" className="text-primary hover:underline">
            Servicios
          </Link>
          <Link to="/app/employees" className="text-primary hover:underline">
            Empleados
          </Link>
          <Link to="/app/settings" className="text-primary hover:underline">
            Horario
          </Link>
        </div>
      </section>
    </div>
  )
}

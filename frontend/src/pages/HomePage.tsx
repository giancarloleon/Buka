import {
  BarChart3,
  CalendarCheck,
  CalendarClock,
  Globe,
  ShieldCheck,
  Smartphone,
  UsersRound,
} from 'lucide-react'
import { Link } from 'react-router'
import { SkipLink } from '@/components/skip-link'
import { ThemeToggle } from '@/components/theme-toggle'
import { Button } from '@/components/ui/button'
import { usePageTitle } from '@/shared/lib/use-page-title'

/** Solo funciones que existen hoy en el producto. */
const features = [
  {
    icon: Globe,
    title: 'Tu página de reservas',
    text: 'Una dirección propia (/b/tu-negocio) donde tus clientes eligen qué reservar, con quién o en qué cancha, y a qué hora, sin descargar nada.',
  },
  {
    icon: CalendarCheck,
    title: 'Sin reservas dobles',
    text: 'Dos clientes no pueden quedarse con la misma hora, ni siquiera si reservan en el mismo segundo.',
  },
  {
    icon: CalendarClock,
    title: 'Horarios a tu medida',
    text: 'Horario partido, descansos, vacaciones y días cerrados. El tiempo de limpieza entre citas se respeta solo.',
  },
  {
    icon: UsersRound,
    title: 'Tu equipo, cada uno con su agenda',
    text: 'Invita a tu equipo: cada profesional gestiona sus citas y, en canchas, recepción lleva todas las reservas.',
  },
  {
    icon: BarChart3,
    title: 'Cifras claras',
    text: 'Reservas, ingresos realizados y previstos, cancelaciones y clientes nuevos, por semana o por mes.',
  },
  {
    icon: ShieldCheck,
    title: 'Tus datos, protegidos',
    text: 'Cada negocio solo ve lo suyo. Contraseñas cifradas y sesiones seguras.',
  },
]

const steps = [
  {
    title: 'Crea tu cuenta',
    text: 'Registra tu barbería, peluquería o canchas deportivas en un par de minutos.',
  },
  {
    title: 'Configura',
    text: 'Añade servicios o modalidades, precios, tu equipo o tus canchas y el horario del local.',
  },
  { title: 'Comparte tu enlace', text: 'Tus clientes reservan solos; tú lo ves todo en tu agenda.' },
]

const YEAR = new Date().getFullYear()

/** Vista de ejemplo de la agenda (ilustración, no son datos reales). */
const exampleSlots = [
  { time: '10:00', name: 'Corte clásico', who: 'Con Luis', status: 'Confirmada' },
  { time: '11:00', name: 'Corte + barba', who: 'Con Marta', status: 'Confirmada' },
  { time: '16:00', name: 'Arreglo de barba', who: 'Con Luis', status: 'Pendiente' },
]

export function HomePage() {
  usePageTitle(undefined)
  return (
    <div className="min-h-svh bg-background">
      <SkipLink />
      <header className="border-b">
        <div className="mx-auto flex h-14 max-w-6xl items-center gap-3 px-4">
          <span className="text-lg font-semibold tracking-tight">
            Reserva<span className="text-primary">Pro</span>
          </span>
          <div className="ml-auto flex items-center gap-1 sm:gap-2">
            <ThemeToggle />
            <Button variant="ghost" size="sm" asChild>
              <Link to="/login">Iniciar sesión</Link>
            </Button>
            <Button size="sm" asChild className="hidden sm:inline-flex">
              <Link to="/register">Registra tu negocio</Link>
            </Button>
          </div>
        </div>
      </header>

      <main id="main" tabIndex={-1} className="outline-none">
        {/* Portada */}
        <section className="mx-auto grid max-w-6xl items-center gap-10 px-4 py-16 md:grid-cols-2 md:py-24">
          <div className="grid gap-6">
            <p className="text-sm font-medium text-primary">
              Para barberías, peluquerías y canchas deportivas
            </p>
            <h1 className="text-4xl font-semibold tracking-tight text-balance md:text-5xl">
              Tu agenda llena, sin llamadas ni reservas dobles
            </h1>
            <p className="text-lg text-muted-foreground text-pretty">
              Tus clientes reservan online a cualquier hora. Tú gestionas citas, equipo y horarios desde un
              solo panel, en el móvil o en el ordenador.
            </p>
            <div className="flex flex-wrap gap-3">
              <Button size="lg" asChild>
                <Link to="/register">Empieza ahora</Link>
              </Button>
              <Button size="lg" variant="outline" asChild>
                <Link to="/login">Ya tengo cuenta</Link>
              </Button>
            </div>
          </div>

          <figure
            aria-label="Vista de ejemplo de la agenda"
            className="rounded-2xl border bg-card p-5 shadow-sm"
          >
            <div className="mb-4 flex items-center justify-between">
              <span className="font-semibold">Hoy</span>
              <span className="text-xs text-muted-foreground">Vista de ejemplo</span>
            </div>
            <ul className="grid gap-2">
              {exampleSlots.map((slot) => (
                <li key={slot.time} className="flex items-center gap-3 rounded-lg border px-3 py-2.5 text-sm">
                  <span className="w-12 font-semibold tabular-nums">{slot.time}</span>
                  <span className="min-w-0 flex-1">
                    <span className="block truncate font-medium">{slot.name}</span>
                    <span className="block truncate text-xs text-muted-foreground">{slot.who}</span>
                  </span>
                  <span
                    className={
                      slot.status === 'Pendiente'
                        ? 'rounded-md border border-warning/40 bg-warning/15 px-2 py-0.5 text-xs font-medium'
                        : 'rounded-md border border-primary/30 bg-primary/10 px-2 py-0.5 text-xs font-medium text-primary'
                    }
                  >
                    {slot.status}
                  </span>
                </li>
              ))}
            </ul>
            <div className="mt-4 flex items-center gap-2 rounded-lg bg-muted px-3 py-2 text-xs text-muted-foreground">
              <Smartphone aria-hidden="true" className="size-4" />
              Nueva reserva desde tu página: 17:30 · Corte clásico
            </div>
          </figure>
        </section>

        {/* Funciones */}
        <section aria-labelledby="features-title" className="border-y bg-muted/40">
          <div className="mx-auto max-w-6xl px-4 py-16">
            <h2 id="features-title" className="text-2xl font-semibold tracking-tight md:text-3xl">
              Todo lo que necesitas para gestionar tus citas
            </h2>
            <ul className="mt-8 grid gap-4 sm:grid-cols-2 lg:grid-cols-3">
              {features.map(({ icon: Icon, title, text }) => (
                <li key={title} className="grid gap-2 rounded-xl border bg-card p-5">
                  <span
                    aria-hidden="true"
                    className="grid size-10 place-items-center rounded-lg bg-accent text-accent-foreground"
                  >
                    <Icon className="size-5" />
                  </span>
                  <h3 className="font-semibold">{title}</h3>
                  <p className="text-sm text-muted-foreground">{text}</p>
                </li>
              ))}
            </ul>
          </div>
        </section>

        {/* Cómo funciona */}
        <section aria-labelledby="steps-title" className="mx-auto max-w-6xl px-4 py-16">
          <h2 id="steps-title" className="text-2xl font-semibold tracking-tight md:text-3xl">
            En marcha en tres pasos
          </h2>
          <ol className="mt-8 grid gap-6 md:grid-cols-3">
            {steps.map((step, i) => (
              <li key={step.title} className="grid gap-2">
                <span
                  aria-hidden="true"
                  className="grid size-9 place-items-center rounded-full bg-primary font-semibold text-primary-foreground"
                >
                  {i + 1}
                </span>
                <h3 className="font-semibold">{step.title}</h3>
                <p className="text-sm text-muted-foreground">{step.text}</p>
              </li>
            ))}
          </ol>
        </section>

        {/* Llamada final */}
        <section className="mx-auto max-w-6xl px-4 pb-20">
          <div className="grid justify-items-center gap-4 rounded-2xl bg-primary px-6 py-12 text-center text-primary-foreground">
            <h2 className="text-2xl font-semibold tracking-tight md:text-3xl">
              Empieza a recibir reservas online
            </h2>
            <p className="max-w-lg opacity-90">Crea tu cuenta, configura tu negocio y comparte tu enlace.</p>
            <Button size="lg" variant="secondary" asChild>
              <Link to="/register">Registra tu negocio</Link>
            </Button>
          </div>
        </section>
      </main>

      <footer className="border-t py-8 text-center text-sm text-muted-foreground">© {YEAR} ReservaPro</footer>
    </div>
  )
}

import { Link } from 'react-router'
import { Button } from '@/components/ui/button'
import { ApiStatus } from '@/features/system/ApiStatus'

/** Página temporal; la landing real se diseña en la F3.7. */
export function HomePage() {
  return (
    <main className="mx-auto flex min-h-svh max-w-2xl flex-col justify-center gap-6 px-6">
      <h1 className="text-4xl font-semibold tracking-tight">
        Reserva<span className="text-primary">Pro</span>
      </h1>
      <p className="text-lg text-muted-foreground">
        Reservas online y gestión para barberías y peluquerías.
      </p>
      <div className="flex flex-wrap gap-3">
        <Button asChild>
          <Link to="/register">Registra tu negocio</Link>
        </Button>
        <Button asChild variant="outline">
          <Link to="/login">Iniciar sesión</Link>
        </Button>
      </div>
      <ApiStatus />
    </main>
  )
}

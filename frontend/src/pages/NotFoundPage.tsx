import { Link } from 'react-router'

export function NotFoundPage() {
  return (
    <main className="mx-auto flex min-h-svh max-w-md flex-col items-center justify-center gap-3 px-6 text-center">
      <p className="text-sm font-medium text-primary">404</p>
      <h1 className="text-2xl font-semibold">Página no encontrada</h1>
      <Link to="/" className="text-primary underline-offset-4 hover:underline">
        Volver al inicio
      </Link>
    </main>
  )
}

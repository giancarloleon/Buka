import { ApiStatus } from '@/features/system/ApiStatus'

/** Página temporal de la Fase 2; la landing real se diseña en la Fase 3. */
export function HomePage() {
  return (
    <main className="mx-auto flex min-h-svh max-w-2xl flex-col justify-center gap-4 px-6">
      <h1 className="text-3xl font-semibold tracking-tight">ReservaPro</h1>
      <p className="text-slate-600">Fundación del proyecto en marcha.</p>
      <ApiStatus />
    </main>
  )
}

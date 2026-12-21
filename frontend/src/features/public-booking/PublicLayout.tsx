import type { ReactNode } from 'react'

type Props = { title: string; subtitle?: ReactNode; children: ReactNode }

/** Marco de las páginas públicas: sin navegación del panel, centrado y legible en móvil. */
export function PublicLayout({ title, subtitle, children }: Props) {
  return (
    <div className="flex min-h-svh flex-col bg-muted/40">
      <header className="border-b bg-background">
        <div className="mx-auto max-w-2xl px-4 py-5">
          <h1 className="text-xl font-semibold tracking-tight">{title}</h1>
          {subtitle && <div className="mt-0.5 text-sm text-muted-foreground">{subtitle}</div>}
        </div>
      </header>
      <main className="mx-auto w-full max-w-2xl flex-1 px-4 py-6">{children}</main>
      <footer className="py-6 text-center text-xs text-muted-foreground">
        Reservas con Reserva<span className="text-primary">Pro</span>
      </footer>
    </div>
  )
}

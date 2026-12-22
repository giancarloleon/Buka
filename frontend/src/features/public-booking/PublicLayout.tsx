import type { ReactNode } from 'react'
import { ThemeToggle } from '@/components/theme-toggle'

type Props = {
  title: string
  subtitle?: ReactNode
  /** Cabecera propia (p. ej. la del negocio); sustituye a `title` y `subtitle`. */
  header?: ReactNode
  children: ReactNode
}

/** Marco de las páginas públicas: sin navegación del panel, centrado y legible en móvil. */
export function PublicLayout({ title, subtitle, header, children }: Props) {
  return (
    <div className="flex min-h-svh flex-col bg-muted/40">
      <header className="border-b bg-background">
        <div className="mx-auto flex max-w-2xl items-start gap-3 px-4 py-5">
          <div className="min-w-0 flex-1">
            {header ?? (
              <>
                <h1 className="text-xl font-semibold tracking-tight">{title}</h1>
                {subtitle && <div className="mt-0.5 text-sm text-muted-foreground">{subtitle}</div>}
              </>
            )}
          </div>
          <ThemeToggle />
        </div>
      </header>
      <main className="mx-auto w-full max-w-2xl flex-1 px-4 py-6">{children}</main>
      <footer className="py-6 text-center text-xs text-muted-foreground">
        Reservas con Reserva<span className="text-primary">Pro</span>
      </footer>
    </div>
  )
}

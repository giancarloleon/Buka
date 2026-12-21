import { LoaderCircle } from 'lucide-react'

export function FullPageSpinner({ label = 'Cargando…' }: { label?: string }) {
  return (
    <div role="status" className="grid min-h-svh place-items-center">
      <LoaderCircle aria-hidden="true" className="size-6 animate-spin text-muted-foreground" />
      <span className="sr-only">{label}</span>
    </div>
  )
}

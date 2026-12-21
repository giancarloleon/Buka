import { useApiReadiness } from './api'

/** Indicador del estado de la API. Sirve para verificar la integración en la Fase 2. */
export function ApiStatus() {
  const { isPending, isError } = useApiReadiness()

  const { label, dot } = isPending
    ? { label: 'Comprobando API…', dot: 'bg-slate-400' }
    : isError
      ? { label: 'API no disponible', dot: 'bg-danger' }
      : { label: 'API operativa', dot: 'bg-success' }

  return (
    <p role="status" className="inline-flex items-center gap-2 text-sm text-slate-600">
      <span aria-hidden="true" className={`size-2 rounded-full ${dot}`} />
      {label}
    </p>
  )
}

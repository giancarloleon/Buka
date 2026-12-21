import { cn } from 'cn'
import { useAvailability } from '@/features/availability/api'
import { formatTime } from '@/shared/lib/datetime'
import { Input } from '@/components/ui/input'
import { Label } from '@/components/ui/label'

type Props = {
  serviceId: string | undefined
  date: string
  employeeId?: string | undefined
  /** Hora local elegida, "HH:MM". */
  value: string
  onChange: (time: string) => void
  idPrefix: string
}

/**
 * Horas libres como botones + hora manual. La hora manual permite al personal
 * atender sin cita o fuera de la rejilla; el backend valida igualmente el
 * horario, los bloqueos y las demás reservas.
 */
export function SlotPicker({ serviceId, date, employeeId, value, onChange, idPrefix }: Props) {
  const { data, isFetching } = useAvailability({
    date,
    ...(serviceId ? { serviceId } : {}),
    ...(employeeId ? { employeeId } : {}),
  })
  const slots = data?.slots.map((s) => formatTime(s.starts_at, data.timezone)) ?? []

  return (
    <div className="grid gap-2">
      <span className="text-sm font-medium">Hora</span>
      {!serviceId ? (
        <p className="text-sm text-muted-foreground">Elige un servicio para ver las horas libres.</p>
      ) : isFetching && !data ? (
        <p className="text-sm text-muted-foreground">Buscando horas libres…</p>
      ) : slots.length === 0 ? (
        <p className="text-sm text-muted-foreground">No hay horas libres ese día para clientes.</p>
      ) : (
        <div role="radiogroup" aria-label="Horas libres" className="flex flex-wrap gap-2">
          {slots.map((time) => (
            <button
              key={time}
              type="button"
              role="radio"
              aria-checked={value === time}
              onClick={() => onChange(time)}
              className={cn(
                'rounded-md border px-2.5 py-1 text-sm font-medium tabular-nums transition-colors',
                'focus-visible:ring-[3px] focus-visible:ring-ring/50 focus-visible:outline-none',
                value === time
                  ? 'border-primary bg-primary text-primary-foreground'
                  : 'bg-background hover:bg-accent hover:text-accent-foreground',
              )}
            >
              {time}
            </button>
          ))}
        </div>
      )}
      <div className="flex items-center gap-2">
        <Label htmlFor={`${idPrefix}-manual-time`} className="text-xs font-normal text-muted-foreground">
          u otra hora
        </Label>
        <Input
          id={`${idPrefix}-manual-time`}
          type="time"
          className="w-32"
          value={value}
          onChange={(e) => onChange(e.target.value)}
        />
      </div>
    </div>
  )
}

import { FormField } from '@/components/form-field'
import { SlotChips } from '@/components/slot-chips'
import { Input } from '@/components/ui/input'
import { FormAlert } from '@/features/auth/components/FormAlert'
import { addDays, formatTime, todayIn } from '@/shared/lib/datetime'
import { usePublicAvailability } from './api'

export type DayTimePickerProps = {
  slug: string
  timezone: string
  maxDays: number
  serviceId: string
  /** '' = cualquier profesional. */
  employeeId: string
  date: string
  time: string
  onDate: (date: string) => void
  onTime: (time: string) => void
}

/** Días (los próximos 14 y un selector de fecha) y horas libres de la página pública. */
export function DayTimePicker({
  slug,
  timezone,
  maxDays,
  serviceId,
  employeeId,
  date,
  time,
  onDate,
  onTime,
}: DayTimePickerProps) {
  const today = todayIn(timezone)
  const lastDay = addDays(today, maxDays)
  const days = Array.from({ length: Math.min(14, maxDays + 1) }, (_, i) => addDays(today, i))
  const { data, isFetching, isError } = usePublicAvailability(slug, {
    serviceId,
    date,
    ...(employeeId ? { employeeId } : {}),
  })
  const times = data?.slots.map((s) => formatTime(s.starts_at, data.timezone)) ?? []

  return (
    <>
      <div role="radiogroup" aria-label="Día" className="-mx-1 flex gap-2 overflow-x-auto px-1 pb-1">
        {days.map((d) => {
          const label = new Intl.DateTimeFormat('es', {
            weekday: 'short',
            day: 'numeric',
            timeZone: 'UTC',
          }).format(new Date(`${d}T12:00:00Z`))
          return (
            <button
              key={d}
              type="button"
              role="radio"
              aria-checked={d === date}
              onClick={() => onDate(d)}
              className={
                d === date
                  ? 'shrink-0 rounded-lg border border-primary bg-primary px-3 py-2 text-sm font-medium text-primary-foreground'
                  : 'shrink-0 rounded-lg border bg-background px-3 py-2 text-sm hover:bg-accent'
              }
            >
              {label}
            </button>
          )
        })}
      </div>
      <FormField label="Otra fecha">
        <Input
          type="date"
          min={today}
          max={lastDay}
          value={date}
          onChange={(e) => e.target.value && onDate(e.target.value)}
        />
      </FormField>

      <div aria-live="polite" aria-busy={isFetching}>
        {isError ? (
          <FormAlert message="No se pudieron cargar las horas. Inténtalo de nuevo." />
        ) : isFetching && !data ? (
          <p className="text-sm text-muted-foreground">Buscando horas libres…</p>
        ) : times.length === 0 ? (
          <p className="text-sm text-muted-foreground">No quedan horas libres este día. Prueba con otro.</p>
        ) : (
          <SlotChips times={times} value={time} onChange={onTime} label="Horas disponibles" size="lg" />
        )}
      </div>
    </>
  )
}

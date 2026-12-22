import { ChevronLeft, ChevronRight } from 'lucide-react'
import { useEffect, useState } from 'react'
import { cn } from 'cn'
import { SlotChips } from '@/components/slot-chips'
import { Button } from '@/components/ui/button'
import { FormAlert } from '@/features/auth/components/FormAlert'
import { addDays, formatTime, todayIn } from '@/shared/lib/datetime'
import { formatMoney } from '@/shared/lib/money'
import { usePublicAvailability, usePublicAvailableDays } from './api'
import { dayPart } from './opening'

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
  /** Con tarifas por franja: moneda para mostrar el precio de cada hora. */
  priceCurrency?: string
  /** Varias horas el mismo día (F7.3): las elegidas, el máximo y el aviso de cambio. */
  multiple?: { values: string[]; max: number; onChange: (times: string[]) => void }
}

const PAGE = 7

/** Fechas AAAA-MM-DD formateadas sin zonas (son días de calendario del negocio). */
function fmt(date: string, options: Intl.DateTimeFormatOptions) {
  return new Intl.DateTimeFormat('es', { ...options, timeZone: 'UTC' }).format(new Date(`${date}T12:00:00Z`))
}

function daysBetween(from: string, to: string) {
  return Math.round((Date.parse(`${to}T00:00:00Z`) - Date.parse(`${from}T00:00:00Z`)) / 86_400_000)
}

const PARTS = [
  { id: 'morning', label: 'Por la mañana' },
  { id: 'afternoon', label: 'Por la tarde' },
  { id: 'evening', label: 'Por la noche' },
] as const

/**
 * Semana de días (con «Hoy» y «Mañana») y horas libres agrupadas por franja. Los
 * días sin horas libres salen desactivados; si el día elegido no tiene ninguna, se
 * pasa solo al primero que sí tenga.
 */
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
  priceCurrency,
  multiple,
}: DayTimePickerProps) {
  const today = todayIn(timezone)
  const lastDay = addDays(today, maxDays)
  const [pageStart, setPageStart] = useState(() =>
    addDays(today, Math.max(0, Math.floor(daysBetween(today, date) / PAGE) * PAGE)),
  )
  const pageLength = Math.min(PAGE, daysBetween(pageStart, lastDay) + 1)
  const days = Array.from({ length: pageLength }, (_, i) => addDays(pageStart, i))
  const pageEnd = days[days.length - 1] ?? pageStart

  const employee = employeeId ? { employeeId } : {}
  const { data: dayData } = usePublicAvailableDays(slug, {
    serviceId,
    from: pageStart,
    days: pageLength,
    ...employee,
  })
  // Sin respuesta (cargando o error), ningún día se marca como no disponible.
  const available = dayData ? new Set(dayData.available) : null
  const { data, isFetching, isError } = usePublicAvailability(slug, { serviceId, date, ...employee })
  const times = data?.slots.map((s) => formatTime(s.starts_at, data.timezone)) ?? []
  const prices =
    priceCurrency && data
      ? Object.fromEntries(
          data.slots
            .filter((s) => s.price_cents !== undefined)
            .map((s) => [
              formatTime(s.starts_at, data.timezone),
              formatMoney(s.price_cents ?? 0, priceCurrency),
            ]),
        )
      : undefined

  // El día elegido no tiene horas (p. ej. hoy ya tarde): saltar al primero de la semana que sí tenga.
  const dateInPage = date >= pageStart && date <= pageEnd
  useEffect(() => {
    const first = dayData?.available[0]
    const chosen = Boolean(time) || (multiple?.values.length ?? 0) > 0
    if (dayData && dateInPage && !dayData.available.includes(date) && first && !chosen) onDate(first)
  }, [dayData, dateInPage, date, time, multiple, onDate])

  const goTo = (start: string) => {
    setPageStart(start)
    onDate(start)
  }
  const month = fmt(pageStart, { month: 'long', year: 'numeric' })
  const endMonth = fmt(pageEnd, { month: 'long', year: 'numeric' })

  return (
    <>
      <div className="grid gap-2">
        <div className="flex items-center justify-between gap-2">
          <p className="text-sm font-medium capitalize" aria-live="polite">
            {month === endMonth ? month : `${fmt(pageStart, { month: 'long' })} – ${endMonth}`}
          </p>
          <div className="flex gap-1">
            <Button
              variant="outline"
              size="icon-sm"
              aria-label="Semana anterior"
              disabled={pageStart <= today}
              onClick={() => goTo(addDays(pageStart, -PAGE) < today ? today : addDays(pageStart, -PAGE))}
            >
              <ChevronLeft aria-hidden="true" />
            </Button>
            <Button
              variant="outline"
              size="icon-sm"
              aria-label="Semana siguiente"
              disabled={pageEnd >= lastDay}
              onClick={() => goTo(addDays(pageStart, PAGE))}
            >
              <ChevronRight aria-hidden="true" />
            </Button>
          </div>
        </div>
        <div role="radiogroup" aria-label="Día" className="grid grid-cols-7 gap-1.5">
          {days.map((d) => {
            const offset = daysBetween(today, d)
            const top = offset === 0 ? 'Hoy' : offset === 1 ? 'Mañana' : fmt(d, { weekday: 'short' })
            const full = fmt(d, { weekday: 'long', day: 'numeric', month: 'long' })
            const closed = available !== null && !available.has(d)
            const selected = d === date
            return (
              <button
                key={d}
                type="button"
                role="radio"
                aria-checked={selected}
                aria-label={closed ? `${full}, sin horas libres` : full}
                disabled={closed}
                onClick={() => onDate(d)}
                className={cn(
                  'grid justify-items-center gap-0.5 rounded-lg border px-1 py-2 text-xs transition-colors',
                  'focus-visible:ring-[3px] focus-visible:ring-ring/50 focus-visible:outline-none',
                  selected
                    ? 'border-primary bg-primary text-primary-foreground'
                    : closed
                      ? 'cursor-not-allowed border-dashed bg-transparent text-muted-foreground/60'
                      : 'bg-background hover:border-primary hover:bg-accent',
                )}
              >
                <span className="max-w-full truncate capitalize">{top}</span>
                <span className="text-lg leading-none font-semibold tabular-nums">
                  {fmt(d, { day: 'numeric' })}
                </span>
              </button>
            )
          })}
        </div>
      </div>

      <div aria-live="polite" aria-busy={isFetching} className="grid gap-4">
        {multiple && multiple.max > 1 && times.length > 0 && (
          <p className="text-sm text-muted-foreground">
            Puedes elegir hasta {multiple.max} horas el mismo día (por ejemplo, 18:00 y 19:00).
          </p>
        )}
        {available && available.size === 0 ? (
          <div className="grid justify-items-start gap-2 text-sm text-muted-foreground">
            <p>No quedan horas libres esta semana.</p>
            {pageEnd < lastDay && (
              <Button variant="outline" size="sm" onClick={() => goTo(addDays(pageStart, PAGE))}>
                Ver la semana siguiente
              </Button>
            )}
          </div>
        ) : isError ? (
          <FormAlert message="No se pudieron cargar las horas. Inténtalo de nuevo." />
        ) : isFetching && !data ? (
          <p className="text-sm text-muted-foreground">Buscando horas libres…</p>
        ) : times.length === 0 ? (
          <p className="text-sm text-muted-foreground">No quedan horas libres este día. Prueba con otro.</p>
        ) : (
          PARTS.map((part) => {
            const group = times.filter((t) => dayPart(t) === part.id)
            if (group.length === 0) return null
            return (
              <div key={part.id} className="grid gap-2">
                <h3 className="text-sm font-medium text-muted-foreground">{part.label}</h3>
                <SlotChips
                  times={group}
                  value={time}
                  onChange={onTime}
                  label={`Horas libres ${part.label.toLowerCase()}`}
                  size="lg"
                  prices={prices}
                  multiple={multiple}
                />
              </div>
            )
          })
        )}
      </div>
    </>
  )
}

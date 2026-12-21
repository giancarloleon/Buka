import { useState } from 'react'
import { formatMoney } from '@/shared/lib/money'
import type { DayStat } from './api'
import { niceTicks } from './ticks'

/** Etiqueta corta de un día: "lun 4". */
function shortDay(date: string): string {
  return new Intl.DateTimeFormat('es', { weekday: 'short', day: 'numeric', timeZone: 'UTC' }).format(
    new Date(`${date}T12:00:00Z`),
  )
}

type Props = { days: DayStat[]; currency: string }

/**
 * Reservas por día (una serie: columnas en el color de marca). Columnas finas
 * con extremo redondeado, rejilla en gris tenue, tooltip por columna y una tabla
 * equivalente para lectores de pantalla.
 */
export function DailyChart({ days, currency }: Props) {
  const [hover, setHover] = useState<number | null>(null)
  const ticks = niceTicks(Math.max(...days.map((d) => d.bookings), 0))
  const top = ticks.at(-1) ?? 1
  // Con muchos días, solo se rotulan algunos en el eje X para que no se pisen.
  const labelEvery = days.length > 14 ? Math.ceil(days.length / 8) : 1
  const active = hover === null ? null : days[hover]

  return (
    <figure className="grid gap-2">
      <div className="relative h-48 pl-8" aria-hidden="true">
        {/* Rejilla y eje Y */}
        {ticks.map((t) => (
          <div
            key={t}
            className="absolute right-0 left-8 border-t border-border"
            style={{ bottom: `${(t / top) * 100}%` }}
          >
            <span className="absolute -top-2 -left-8 w-6 text-right text-[11px] text-muted-foreground tabular-nums">
              {t}
            </span>
          </div>
        ))}
        {/* Columnas */}
        <div className="absolute inset-0 left-8 flex items-end gap-0.5">
          {days.map((d, i) => (
            <div
              key={d.date}
              className="relative flex h-full flex-1 items-end justify-center"
              onMouseEnter={() => setHover(i)}
              onMouseLeave={() => setHover(null)}
            >
              <div
                className={
                  hover === i
                    ? 'w-full max-w-6 rounded-t bg-primary'
                    : 'w-full max-w-6 rounded-t bg-primary/85'
                }
                style={{ height: `${(d.bookings / top) * 100}%`, minHeight: d.bookings > 0 ? 2 : 0 }}
              />
            </div>
          ))}
        </div>
        {active && hover !== null && (
          <div
            role="tooltip"
            className="pointer-events-none absolute top-0 z-10 -translate-x-1/2 rounded-md border bg-popover px-2.5 py-1.5 text-xs text-popover-foreground shadow-md"
            style={{ left: `calc(2rem + (100% - 2rem) * ${(hover + 0.5) / days.length})` }}
          >
            <div className="font-medium">{shortDay(active.date)}</div>
            <div className="tabular-nums">
              {active.bookings} {active.bookings === 1 ? 'reserva' : 'reservas'} ·{' '}
              {formatMoney(active.revenue_cents, currency)}
            </div>
          </div>
        )}
      </div>
      <div className="flex gap-0.5 pl-8 text-[11px] text-muted-foreground" aria-hidden="true">
        {days.map((d, i) => (
          <span key={d.date} className="flex-1 truncate text-center">
            {i % labelEvery === 0 ? shortDay(d.date) : ''}
          </span>
        ))}
      </div>
      <table className="sr-only">
        <caption>Reservas e ingresos por día</caption>
        <thead>
          <tr>
            <th scope="col">Día</th>
            <th scope="col">Reservas</th>
            <th scope="col">Ingresos</th>
          </tr>
        </thead>
        <tbody>
          {days.map((d) => (
            <tr key={d.date}>
              <th scope="row">{shortDay(d.date)}</th>
              <td>{d.bookings}</td>
              <td>{formatMoney(d.revenue_cents, currency)}</td>
            </tr>
          ))}
        </tbody>
      </table>
    </figure>
  )
}

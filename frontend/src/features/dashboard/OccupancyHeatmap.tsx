import { useState } from 'react'
import { type HeatCell, occupancyPercent } from './api'

const WEEKDAYS = ['Lunes', 'Martes', 'Miércoles', 'Jueves', 'Viernes', 'Sábado', 'Domingo']

/**
 * Escala secuencial de un solo tono (el color de marca, de claro a oscuro). Los
 * pasos son opacidades del token `primary`, así que valen en modo claro y oscuro.
 */
const STEPS = [
  { upTo: 0.2, className: 'bg-primary/15', label: 'Menos del 20 %' },
  { upTo: 0.4, className: 'bg-primary/35', label: '20–40 %' },
  { upTo: 0.6, className: 'bg-primary/55', label: '40–60 %' },
  { upTo: 0.8, className: 'bg-primary/75', label: '60–80 %' },
  { upTo: Infinity, className: 'bg-primary', label: '80 % o más' },
] as const

function stepFor(booked: number, open: number) {
  const ratio = open === 0 ? 0 : booked / open
  return STEPS.find((s) => ratio < s.upTo) ?? STEPS[4]
}

function hourLabel(hour: number): string {
  return `${String(hour).padStart(2, '0')}:00`
}

/**
 * Mapa de calor de ocupación: filas = días de la semana, columnas = horas locales.
 * Solo se muestran los días y el tramo de horas con horario abierto. Tooltip por
 * celda y tabla equivalente para lectores de pantalla.
 */
export function OccupancyHeatmap({ cells }: { cells: HeatCell[] }) {
  const [hover, setHover] = useState<HeatCell | null>(null)
  if (cells.length === 0) {
    return <p className="text-sm text-muted-foreground">No hubo horario abierto en el periodo.</p>
  }
  const days = [...new Set(cells.map((c) => c.weekday))].sort((a, b) => a - b)
  const first = Math.min(...cells.map((c) => c.hour))
  const last = Math.max(...cells.map((c) => c.hour))
  const hours = Array.from({ length: last - first + 1 }, (_, i) => first + i)
  const byKey = new Map(cells.map((c) => [`${c.weekday}-${c.hour}`, c]))
  const labelEvery = hours.length > 12 ? 3 : hours.length > 6 ? 2 : 1

  return (
    <figure className="grid gap-3">
      <div className="overflow-x-auto" aria-hidden="true">
        <div
          className="grid min-w-max gap-0.5"
          style={{ gridTemplateColumns: `2.5rem repeat(${hours.length}, minmax(1.25rem, 1fr))` }}
          onMouseLeave={() => setHover(null)}
        >
          <span />
          {hours.map((h, i) => (
            <span key={h} className="text-center text-[11px] text-muted-foreground tabular-nums">
              {i % labelEvery === 0 ? h : ''}
            </span>
          ))}
          {days.map((d) => (
            <div key={d} className="contents">
              <span className="self-center text-xs text-muted-foreground">
                {WEEKDAYS[d - 1]?.slice(0, 3)}
              </span>
              {hours.map((h) => {
                const cell = byKey.get(`${d}-${h}`)
                if (!cell) return <span key={h} className="h-6 rounded-sm" />
                const active = hover === cell
                return (
                  <span
                    key={h}
                    data-testid={`heat-${d}-${h}`}
                    onMouseEnter={() => setHover(cell)}
                    className={`h-6 rounded-sm ${stepFor(cell.booked_minutes, cell.open_minutes).className} ${
                      active ? 'ring-2 ring-ring ring-offset-1 ring-offset-background' : ''
                    }`}
                  />
                )
              })}
            </div>
          ))}
        </div>
      </div>

      <div className="flex min-h-5 flex-wrap items-center justify-between gap-3 text-xs">
        <p className="text-muted-foreground tabular-nums" aria-hidden="true">
          {hover
            ? `${WEEKDAYS[hover.weekday - 1]} ${hourLabel(hover.hour)} · ${occupancyPercent(
                hover.booked_minutes,
                hover.open_minutes,
              )} ocupado (${hover.booked_minutes} de ${hover.open_minutes} min)`
            : 'Pasa el ratón o toca una celda para ver el detalle.'}
        </p>
        <div className="flex items-center gap-1.5 text-muted-foreground" aria-hidden="true">
          <span>Menos</span>
          {STEPS.map((s) => (
            <span key={s.label} title={s.label} className={`size-3.5 rounded-sm ${s.className}`} />
          ))}
          <span>Más</span>
        </div>
      </div>

      <table className="sr-only">
        <caption>Ocupación por día de la semana y hora</caption>
        <thead>
          <tr>
            <th scope="col">Día</th>
            <th scope="col">Hora</th>
            <th scope="col">Ocupación</th>
          </tr>
        </thead>
        <tbody>
          {cells.map((c) => (
            <tr key={`${c.weekday}-${c.hour}`}>
              <th scope="row">{WEEKDAYS[c.weekday - 1]}</th>
              <td>{hourLabel(c.hour)}</td>
              <td>
                {occupancyPercent(c.booked_minutes, c.open_minutes)} ({c.booked_minutes} de {c.open_minutes}{' '}
                min)
              </td>
            </tr>
          ))}
        </tbody>
      </table>
    </figure>
  )
}

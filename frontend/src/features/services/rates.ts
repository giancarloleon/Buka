/**
 * El editor agrupa las franjas iguales de varios días en una sola fila
 * («L–V 18:00–23:00 · S/ 90»); la API guarda una franja por día.
 */
import type { Rate } from './api'

export type RateRow = { days: number[]; starts_at: string; ends_at: string; price_cents: number }

export const WEEKDAY_SHORT = ['L', 'M', 'X', 'J', 'V', 'S', 'D'] as const
export const WEEKDAY_NAMES = [
  'lunes',
  'martes',
  'miércoles',
  'jueves',
  'viernes',
  'sábado',
  'domingo',
] as const

/** Franjas de la API → filas del editor (mismas horas y precio = misma fila). */
export function groupRates(rates: Rate[]): RateRow[] {
  const rows = new Map<string, RateRow>()
  for (const r of [...rates].sort((a, b) => a.weekday - b.weekday)) {
    const key = `${r.starts_at}|${r.ends_at}|${r.price_cents}`
    const row = rows.get(key)
    if (row) row.days.push(r.weekday)
    else
      rows.set(key, {
        days: [r.weekday],
        starts_at: r.starts_at,
        ends_at: r.ends_at,
        price_cents: r.price_cents,
      })
  }
  return [...rows.values()].sort(
    (a, b) => (a.days[0] ?? 0) - (b.days[0] ?? 0) || a.starts_at.localeCompare(b.starts_at),
  )
}

/** Filas del editor → franjas de la API (una por día marcado). */
export function expandRows(rows: RateRow[]): Rate[] {
  return rows.flatMap((row) =>
    [...row.days]
      .sort((a, b) => a - b)
      .map((weekday) => ({
        weekday,
        starts_at: row.starts_at,
        ends_at: row.ends_at,
        price_cents: row.price_cents,
      })),
  )
}

/** «L–V», «S y D», «L, X, V» o «Todos los días». */
export function daysLabel(days: number[]): string {
  const sorted = [...new Set(days)].sort((a, b) => a - b)
  if (sorted.length === 7) return 'Todos los días'
  const consecutive = sorted.every((d, i) => i === 0 || d === (sorted[i - 1] ?? 0) + 1)
  const name = (d: number) => WEEKDAY_SHORT[d - 1] ?? '?'
  if (sorted.length > 2 && consecutive)
    return `${name(sorted[0] ?? 1)}–${name(sorted[sorted.length - 1] ?? 7)}`
  if (sorted.length === 2) return `${name(sorted[0] ?? 1)} y ${name(sorted[1] ?? 7)}`
  return sorted.map(name).join(', ')
}

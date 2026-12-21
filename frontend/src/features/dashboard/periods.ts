/** Periodos del panel como rangos de fechas locales (AAAA-MM-DD, ambos incluidos). */
import { addDays } from '@/shared/lib/datetime'

export type PeriodId = 'this_week' | 'last_week' | 'this_month' | 'last_30'

export const periods: { id: PeriodId; label: string }[] = [
  { id: 'this_week', label: 'Esta semana' },
  { id: 'last_week', label: 'Semana pasada' },
  { id: 'this_month', label: 'Este mes' },
  { id: 'last_30', label: 'Últimos 30 días' },
]

/** Día de la semana ISO (1 = lunes … 7 = domingo) de una fecha AAAA-MM-DD. */
function isoWeekday(date: string): number {
  const d = new Date(`${date}T12:00:00Z`).getUTCDay()
  return d === 0 ? 7 : d
}

/** Lunes de la semana de `date`. */
export function startOfWeek(date: string): string {
  return addDays(date, 1 - isoWeekday(date))
}

export function periodRange(id: PeriodId, today: string): { from: string; to: string } {
  switch (id) {
    case 'this_week': {
      const from = startOfWeek(today)
      return { from, to: addDays(from, 6) }
    }
    case 'last_week': {
      const from = addDays(startOfWeek(today), -7)
      return { from, to: addDays(from, 6) }
    }
    case 'this_month': {
      const from = `${today.slice(0, 7)}-01`
      const nextMonth = new Date(`${from}T12:00:00Z`)
      nextMonth.setUTCMonth(nextMonth.getUTCMonth() + 1)
      return { from, to: addDays(nextMonth.toISOString().slice(0, 10), -1) }
    }
    case 'last_30':
      return { from: addDays(today, -29), to: today }
  }
}

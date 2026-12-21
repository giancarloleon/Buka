/**
 * Lógica del editor de horario, separada de la UI para poder probarla.
 * Replica las reglas del backend (`branches/domain.rs`) para dar feedback inmediato.
 */
import type { HoursInterval } from './api'

export const WEEKDAYS = [
  { value: 1, label: 'Lunes' },
  { value: 2, label: 'Martes' },
  { value: 3, label: 'Miércoles' },
  { value: 4, label: 'Jueves' },
  { value: 5, label: 'Viernes' },
  { value: 6, label: 'Sábado' },
  { value: 7, label: 'Domingo' },
] as const

export const MAX_INTERVALS_PER_DAY = 4

export type Slot = { opens_at: string; closes_at: string }
/** Tramos por día (1–7). Un día sin tramos está cerrado. */
export type Week = Record<number, Slot[]>

export function emptyWeek(): Week {
  return Object.fromEntries(WEEKDAYS.map((d) => [d.value, []]))
}

export function weekFromIntervals(intervals: HoursInterval[]): Week {
  const week = emptyWeek()
  for (const { weekday, opens_at, closes_at } of intervals) {
    week[weekday]?.push({ opens_at, closes_at })
  }
  return week
}

/** Clave estable de un tramo para asociarle errores: "día-índice". */
export const slotKey = (weekday: number, index: number) => `${weekday}-${index}`

/**
 * Convierte la semana en la lista que espera la API y recuerda a qué tramo
 * corresponde cada posición, para mostrar los errores `intervals[i]` del servidor.
 */
export function toPayload(week: Week): { intervals: HoursInterval[]; keys: string[] } {
  const intervals: HoursInterval[] = []
  const keys: string[] = []
  for (const { value: weekday } of WEEKDAYS) {
    week[weekday]?.forEach((slot, index) => {
      intervals.push({ weekday, ...slot })
      keys.push(slotKey(weekday, index))
    })
  }
  return { intervals, keys }
}

/** Errores por tramo (clave → mensaje). Vacío si el horario es válido. */
export function validateWeek(week: Week): Record<string, string> {
  const errors: Record<string, string> = {}
  for (const { value: weekday } of WEEKDAYS) {
    const slots = week[weekday] ?? []
    slots.forEach((slot, i) => {
      if (!slot.opens_at || !slot.closes_at) errors[slotKey(weekday, i)] = 'Indica ambas horas'
      else if (slot.opens_at >= slot.closes_at) {
        errors[slotKey(weekday, i)] = 'La apertura debe ser anterior al cierre'
      }
    })
    // "HH:MM" se compara correctamente como texto.
    const order = slots.map((s, i) => ({ ...s, i })).sort((a, b) => a.opens_at.localeCompare(b.opens_at))
    for (let k = 1; k < order.length; k++) {
      const prev = order[k - 1]
      const cur = order[k]
      if (prev && cur && cur.opens_at < prev.closes_at) {
        errors[slotKey(weekday, cur.i)] ??= 'Se solapa con otro tramo'
      }
    }
  }
  return errors
}

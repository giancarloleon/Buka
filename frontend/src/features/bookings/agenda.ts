/** Lógica de la agenda separada de la UI. */
import { addDays, todayIn } from '@/shared/lib/datetime'
import type { Booking } from './api'

/**
 * Rango UTC amplio (día anterior a día siguiente) para pedir las reservas de un
 * día local sin tener que convertir zonas horarias en el navegador; después se
 * filtran con `isOnLocalDate`.
 */
export function wideRange(date: string): { from: string; to: string } {
  return { from: `${addDays(date, -1)}T00:00:00Z`, to: `${addDays(date, 2)}T00:00:00Z` }
}

/** ¿La reserva empieza en ese día (AAAA-MM-DD) en la zona de su sucursal? */
export function isOnLocalDate(b: Pick<Booking, 'starts_at' | 'timezone'>, date: string): boolean {
  return todayIn(b.timezone, new Date(b.starts_at)) === date
}

/** Agrupa por empleado (orden alfabético) y ordena cada grupo por hora. */
export function groupByEmployee(
  bookings: Booking[],
): { employeeId: string; name: string; items: Booking[] }[] {
  const groups = new Map<string, { employeeId: string; name: string; items: Booking[] }>()
  for (const b of bookings) {
    const g = groups.get(b.employee_id) ?? { employeeId: b.employee_id, name: b.employee_name, items: [] }
    g.items.push(b)
    groups.set(b.employee_id, g)
  }
  return [...groups.values()]
    .map((g) => ({ ...g, items: g.items.sort((a, b) => a.starts_at.localeCompare(b.starts_at)) }))
    .sort((a, b) => a.name.localeCompare(b.name, 'es'))
}

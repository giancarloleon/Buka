/**
 * Horario del local para la página pública: estado de hoy («Abierto ahora · hasta
 * las 19:00») y la semana completa. Funciones puras: la hora llega como parámetro
 * y todo se calcula en la zona horaria del negocio, no en la del navegador.
 */

export type OpeningWindow = { weekday: number; opens_at: string; closes_at: string }

export type TodayStatus =
  { kind: 'open'; until: string } | { kind: 'opens_later'; at: string } | { kind: 'closed_today' }

const WEEKDAYS = ['lunes', 'martes', 'miércoles', 'jueves', 'viernes', 'sábado', 'domingo'] as const

/** Día de la semana (1 = lunes … 7 = domingo) y hora "HH:MM" en `timeZone`. */
export function localNow(timeZone: string, now: Date): { weekday: number; time: string } {
  const parts = new Intl.DateTimeFormat('en-US', {
    timeZone,
    weekday: 'short',
    hour: '2-digit',
    minute: '2-digit',
    hourCycle: 'h23',
  }).formatToParts(now)
  const get = (type: string) => parts.find((p) => p.type === type)?.value ?? ''
  const weekday = ['Mon', 'Tue', 'Wed', 'Thu', 'Fri', 'Sat', 'Sun'].indexOf(get('weekday')) + 1
  return { weekday, time: `${get('hour')}:${get('minute')}` }
}

/** ¿Está abierto ahora? Si no, ¿abre más tarde hoy? (Las horas "HH:MM" se comparan como texto.) */
export function todayStatus(hours: OpeningWindow[], timeZone: string, now: Date): TodayStatus {
  const { weekday, time } = localNow(timeZone, now)
  const today = hours
    .filter((h) => h.weekday === weekday)
    .sort((a, b) => a.opens_at.localeCompare(b.opens_at))
  const current = today.find((h) => h.opens_at <= time && time < h.closes_at)
  if (current) return { kind: 'open', until: current.closes_at }
  const next = today.find((h) => h.opens_at > time)
  return next ? { kind: 'opens_later', at: next.opens_at } : { kind: 'closed_today' }
}

export function statusLabel(status: TodayStatus): string {
  switch (status.kind) {
    case 'open':
      return `Abierto ahora · hasta las ${status.until}`
    case 'opens_later':
      return `Cerrado ahora · abre hoy a las ${status.at}`
    case 'closed_today':
      return 'Hoy cerrado'
  }
}

/** Semana de lunes a domingo: «09:00–13:00, 15:00–19:00» o «Cerrado». */
export function weekSchedule(hours: OpeningWindow[]): { weekday: number; day: string; text: string }[] {
  return WEEKDAYS.map((day, i) => {
    const windows = hours
      .filter((h) => h.weekday === i + 1)
      .sort((a, b) => a.opens_at.localeCompare(b.opens_at))
      .map((h) => `${h.opens_at}–${h.closes_at}`)
    return { weekday: i + 1, day, text: windows.length ? windows.join(', ') : 'Cerrado' }
  })
}

/** Enlace de WhatsApp solo para teléfonos en formato internacional (+51 999 …). */
export function whatsappLink(phone: string): string | null {
  if (!phone.trim().startsWith('+')) return null
  const digits = phone.replace(/\D/g, '')
  return digits.length >= 8 ? `https://wa.me/${digits}` : null
}

export function mapsLink(address: string): string {
  return `https://www.google.com/maps/search/?api=1&query=${encodeURIComponent(address)}`
}

/** «Mañana», «Tarde» y «Noche» para agrupar las horas libres. */
export function dayPart(time: string): 'morning' | 'afternoon' | 'evening' {
  if (time < '12:00') return 'morning'
  if (time < '18:00') return 'afternoon'
  return 'evening'
}

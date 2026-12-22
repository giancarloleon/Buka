import { dayPart, localNow, mapsLink, statusLabel, todayStatus, weekSchedule, whatsappLink } from './opening'

const LIMA = 'America/Lima'
// Lima es UTC-5 todo el año: el lunes 4 de enero de 2027 a las 10:30 en Lima son las 15:30 UTC.
const mondayAt = (time: string) => {
  const [h = 0, m = 0] = time.split(':').map(Number)
  return new Date(Date.UTC(2027, 0, 4, h + 5, m))
}
const hours = [
  { weekday: 1, opens_at: '15:00', closes_at: '19:00' },
  { weekday: 1, opens_at: '09:00', closes_at: '13:00' },
  { weekday: 6, opens_at: '10:00', closes_at: '14:00' },
]

describe('horario de la página pública', () => {
  it('calcula el día y la hora en la zona del negocio', () => {
    expect(localNow(LIMA, mondayAt('10:30'))).toEqual({ weekday: 1, time: '10:30' })
    // 23:30 en Lima del lunes ya es martes en UTC: manda la zona del negocio.
    expect(localNow(LIMA, mondayAt('23:30'))).toEqual({ weekday: 1, time: '23:30' })
  })

  it('dice si está abierto, si abre más tarde o si hoy cierra', () => {
    expect(todayStatus(hours, LIMA, mondayAt('10:30'))).toEqual({ kind: 'open', until: '13:00' })
    expect(todayStatus(hours, LIMA, mondayAt('13:00'))).toEqual({ kind: 'opens_later', at: '15:00' })
    expect(todayStatus(hours, LIMA, mondayAt('08:00'))).toEqual({ kind: 'opens_later', at: '09:00' })
    expect(todayStatus(hours, LIMA, mondayAt('19:00'))).toEqual({ kind: 'closed_today' })
    expect(todayStatus([], LIMA, mondayAt('10:00'))).toEqual({ kind: 'closed_today' })
    expect(statusLabel({ kind: 'open', until: '13:00' })).toBe('Abierto ahora · hasta las 13:00')
  })

  it('resume la semana en orden', () => {
    const week = weekSchedule(hours)
    expect(week).toHaveLength(7)
    expect(week[0]).toEqual({ weekday: 1, day: 'lunes', text: '09:00–13:00, 15:00–19:00' })
    expect(week[1]?.text).toBe('Cerrado')
    expect(week[5]?.text).toBe('10:00–14:00')
  })

  it('enlaces de WhatsApp y mapa', () => {
    expect(whatsappLink('+51 999 111 222')).toBe('https://wa.me/51999111222')
    expect(whatsappLink('999 111 222')).toBeNull()
    expect(mapsLink('Av. Larco 123, Miraflores')).toBe(
      'https://www.google.com/maps/search/?api=1&query=Av.%20Larco%20123%2C%20Miraflores',
    )
  })

  it('agrupa las horas en mañana, tarde y noche', () => {
    expect(['09:00', '11:45', '12:00', '17:59', '18:00'].map(dayPart)).toEqual([
      'morning',
      'morning',
      'afternoon',
      'afternoon',
      'evening',
    ])
  })
})

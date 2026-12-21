import { addDays, formatTime, todayIn } from './datetime'

describe('datetime', () => {
  it('muestra la hora en la zona de la sucursal, no en la del navegador', () => {
    // 14:00 UTC = 09:00 en Lima = 15:00 en Madrid (invierno).
    expect(formatTime('2027-01-04T14:00:00Z', 'America/Lima')).toBe('09:00')
    expect(formatTime('2027-01-04T14:00:00Z', 'Europe/Madrid')).toBe('15:00')
  })

  it('calcula "hoy" en la zona indicada', () => {
    const now = new Date('2027-01-05T03:00:00Z') // aún día 4 en Lima
    expect(todayIn('America/Lima', now)).toBe('2027-01-04')
    expect(todayIn('Europe/Madrid', now)).toBe('2027-01-05')
  })

  it('suma días cruzando meses y años', () => {
    expect(addDays('2026-12-31', 1)).toBe('2027-01-01')
    expect(addDays('2027-03-01', -1)).toBe('2027-02-28')
  })
})

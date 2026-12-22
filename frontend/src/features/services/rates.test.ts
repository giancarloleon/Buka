import { daysLabel, expandRows, groupRates } from './rates'

const night = (weekday: number) => ({ weekday, starts_at: '18:00', ends_at: '23:00', price_cents: 9000 })

describe('tarifas por franja en el editor', () => {
  it('agrupa los días con la misma franja y precio, y vuelve a separarlos', () => {
    const rates = [night(5), night(1), night(2), night(3), night(4), { ...night(6), starts_at: '08:00' }]
    const rows = groupRates(rates)
    expect(rows).toEqual([
      { days: [1, 2, 3, 4, 5], starts_at: '18:00', ends_at: '23:00', price_cents: 9000 },
      { days: [6], starts_at: '08:00', ends_at: '23:00', price_cents: 9000 },
    ])
    expect(expandRows(rows)).toEqual([
      night(1),
      night(2),
      night(3),
      night(4),
      night(5),
      { ...night(6), starts_at: '08:00' },
    ])
  })

  it('nombra los días de forma corta', () => {
    expect(daysLabel([1, 2, 3, 4, 5])).toBe('L–V')
    expect(daysLabel([7, 6])).toBe('S y D')
    expect(daysLabel([1, 3, 5])).toBe('L, X, V')
    expect(daysLabel([1, 2, 3, 4, 5, 6, 7])).toBe('Todos los días')
    expect(daysLabel([4])).toBe('J')
  })
})

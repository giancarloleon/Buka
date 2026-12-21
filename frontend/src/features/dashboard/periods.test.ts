import { periodRange, startOfWeek } from './periods'

describe('periodos del panel', () => {
  it('la semana empieza en lunes', () => {
    expect(startOfWeek('2027-01-06')).toBe('2027-01-04') // miércoles → lunes
    expect(startOfWeek('2027-01-10')).toBe('2027-01-04') // domingo → lunes anterior
    expect(startOfWeek('2027-01-04')).toBe('2027-01-04')
  })

  it('calcula cada periodo', () => {
    const today = '2027-01-06'
    expect(periodRange('this_week', today)).toEqual({ from: '2027-01-04', to: '2027-01-10' })
    expect(periodRange('last_week', today)).toEqual({ from: '2026-12-28', to: '2027-01-03' })
    expect(periodRange('this_month', today)).toEqual({ from: '2027-01-01', to: '2027-01-31' })
    expect(periodRange('last_30', today)).toEqual({ from: '2026-12-08', to: '2027-01-06' })
  })

  it('el mes respeta febrero y los bisiestos', () => {
    expect(periodRange('this_month', '2027-02-15').to).toBe('2027-02-28')
    expect(periodRange('this_month', '2028-02-15').to).toBe('2028-02-29')
  })
})

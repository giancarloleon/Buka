import { emptyWeek, slotKey, toPayload, validateWeek, weekFromIntervals } from './hours'

describe('editor de horario', () => {
  it('convierte entre la API y la semana, conservando el orden por día', () => {
    const week = weekFromIntervals([
      { weekday: 2, opens_at: '09:00', closes_at: '19:00' },
      { weekday: 1, opens_at: '09:00', closes_at: '13:00' },
      { weekday: 1, opens_at: '15:00', closes_at: '19:00' },
    ])
    const { intervals, keys } = toPayload(week)
    expect(intervals.map((i) => i.weekday)).toEqual([1, 1, 2])
    expect(keys).toEqual(['1-0', '1-1', '2-0'])
  })

  it('una semana vacía es válida (todo cerrado)', () => {
    expect(validateWeek(emptyWeek())).toEqual({})
    expect(toPayload(emptyWeek()).intervals).toEqual([])
  })

  it('detecta tramos invertidos, incompletos y solapados', () => {
    const week = emptyWeek()
    week[1] = [
      { opens_at: '09:00', closes_at: '14:00' },
      { opens_at: '13:00', closes_at: '19:00' },
    ]
    week[2] = [{ opens_at: '18:00', closes_at: '10:00' }]
    week[3] = [{ opens_at: '', closes_at: '10:00' }]
    week[4] = [
      { opens_at: '09:00', closes_at: '13:00' },
      { opens_at: '13:00', closes_at: '19:00' },
    ]
    const errors = validateWeek(week)
    expect(Object.keys(errors).sort()).toEqual([slotKey(1, 1), slotKey(2, 0), slotKey(3, 0)])
  })
})

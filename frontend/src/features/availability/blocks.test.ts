import { blockFormSchema, toLocalRange } from './blocks'

const base = { from_date: '2027-01-04', to_date: '2027-01-06', reason: '' }

describe('bloqueos', () => {
  it('todo el día cubre hasta las 00:00 del día siguiente al último', () => {
    expect(toLocalRange({ ...base, all_day: true, from_time: '', to_time: '' })).toEqual({
      starts_at: '2027-01-04T00:00',
      ends_at: '2027-01-07T00:00',
    })
  })

  it('con horas usa la fecha y hora de inicio y de fin', () => {
    expect(toLocalRange({ ...base, all_day: false, from_time: '09:00', to_time: '13:30' })).toEqual({
      starts_at: '2027-01-04T09:00',
      ends_at: '2027-01-06T13:30',
    })
  })

  it('sin «todo el día» exige ambas horas', () => {
    const result = blockFormSchema.safeParse({ ...base, all_day: false, from_time: '09:00', to_time: '' })
    expect(result.success).toBe(false)
    expect(result.error?.issues[0]?.path).toEqual(['to_time'])
  })
})

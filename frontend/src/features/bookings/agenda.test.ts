import { availableActions } from './api'
import { groupByEmployee, isOnLocalDate, wideRange } from './agenda'

const base = {
  starts_at: '2027-01-05T03:00:00Z', // 4 de enero, 22:00 en Lima
  timezone: 'America/Lima',
}

describe('agenda', () => {
  it('filtra por el día local de la sucursal', () => {
    expect(isOnLocalDate(base, '2027-01-04')).toBe(true)
    expect(isOnLocalDate(base, '2027-01-05')).toBe(false)
  })

  it('pide un rango que cubre el día local en cualquier zona', () => {
    expect(wideRange('2027-01-04')).toEqual({ from: '2027-01-03T00:00:00Z', to: '2027-01-06T00:00:00Z' })
  })

  it('agrupa por empleado y ordena por hora', () => {
    const mk = (employee_id: string, employee_name: string, starts_at: string) =>
      ({ employee_id, employee_name, starts_at }) as Parameters<typeof groupByEmployee>[0][number]
    const groups = groupByEmployee([
      mk('e2', 'Marta', '2027-01-04T15:00:00Z'),
      mk('e1', 'Luis', '2027-01-04T16:00:00Z'),
      mk('e1', 'Luis', '2027-01-04T14:00:00Z'),
    ])
    expect(groups.map((g) => g.name)).toEqual(['Luis', 'Marta'])
    expect(groups[0]?.items.map((b) => b.starts_at)).toEqual(['2027-01-04T14:00:00Z', '2027-01-04T16:00:00Z'])
  })

  it('las acciones dependen del estado y de si la cita ya empezó', () => {
    const now = new Date('2027-01-04T15:00:00Z')
    const future = '2027-01-04T16:00:00Z'
    const past = '2027-01-04T14:00:00Z'
    expect(availableActions({ status: 'pending', starts_at: future }, now)).toMatchObject({
      confirm: true,
      complete: false,
      cancel: true,
    })
    expect(availableActions({ status: 'confirmed', starts_at: future }, now)).toMatchObject({
      complete: false,
      noShow: false,
      reschedule: true,
    })
    expect(availableActions({ status: 'confirmed', starts_at: past }, now)).toMatchObject({
      complete: true,
      noShow: true,
    })
    expect(Object.values(availableActions({ status: 'cancelled', starts_at: past }, now)).some(Boolean)).toBe(
      false,
    )
  })
})

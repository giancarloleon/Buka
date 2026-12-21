import { layoutDay, toMinutes, visibleHours } from './layout'

const item = (id: string, from: string, to: string) => ({ id, start: toMinutes(from), end: toMinutes(to) })

describe('layoutDay', () => {
  it('sin solapes: un solo carril', () => {
    const placed = layoutDay([item('a', '09:00', '09:30'), item('b', '09:30', '10:00')])
    expect(placed.map((p) => [p.id, p.lane, p.lanes])).toEqual([
      ['a', 0, 1],
      ['b', 0, 1],
    ])
  })

  it('los solapes se reparten el ancho y se reutilizan carriles libres', () => {
    const placed = layoutDay([
      item('a', '09:00', '10:00'),
      item('b', '09:15', '09:45'),
      item('c', '09:50', '10:30'), // cabe en el carril de b
      item('d', '11:00', '11:30'), // grupo nuevo
    ])
    const byId = Object.fromEntries(placed.map((p) => [p.id, [p.lane, p.lanes]]))
    expect(byId).toEqual({ a: [0, 2], b: [1, 2], c: [1, 2], d: [0, 1] })
  })

  it('tres a la vez → tres carriles', () => {
    const placed = layoutDay([
      item('a', '10:00', '11:00'),
      item('b', '10:00', '11:00'),
      item('c', '10:30', '11:30'),
    ])
    expect(new Set(placed.map((p) => p.lane))).toEqual(new Set([0, 1, 2]))
    expect(placed.every((p) => p.lanes === 3)).toBe(true)
  })
})

describe('visibleHours', () => {
  it('usa el horario y se amplía para incluir citas fuera de él', () => {
    expect(visibleHours([toMinutes('09:00')], [toMinutes('20:00')], [])).toEqual({ from: 9, to: 20 })
    expect(visibleHours([toMinutes('09:00')], [toMinutes('20:00')], [item('x', '07:30', '08:00')])).toEqual({
      from: 7,
      to: 20,
    })
  })

  it('sin horario usa 8–20', () => {
    expect(visibleHours([], [], [])).toEqual({ from: 8, to: 20 })
  })
})

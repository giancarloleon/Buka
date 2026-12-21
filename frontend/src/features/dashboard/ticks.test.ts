import { niceTicks } from './ticks'

describe('niceTicks', () => {
  it('redondea a pasos limpios', () => {
    expect(niceTicks(7)).toEqual([0, 2, 4, 6, 8])
    expect(niceTicks(10)).toEqual([0, 5, 10])
    expect(niceTicks(37)).toEqual([0, 10, 20, 30, 40])
    expect(niceTicks(1)).toEqual([0, 1])
    expect(niceTicks(3)).toEqual([0, 1, 2, 3])
  })

  it('sin datos devuelve un eje mínimo', () => {
    expect(niceTicks(0)).toEqual([0, 1])
  })
})

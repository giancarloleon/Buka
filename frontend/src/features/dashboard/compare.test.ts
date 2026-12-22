import { changeText, pointsChange, relativeChange } from './api'

describe('comparación de periodos', () => {
  it('calcula el cambio relativo y en puntos', () => {
    expect(relativeChange(9, 4)).toBe(125)
    expect(relativeChange(3, 0)).toBeNull()
    expect(pointsChange([1, 10], [1, 5])).toBe(-10)
    expect(pointsChange([1, 4], [0, 0])).toBeNull()
  })

  it('lo describe en una frase', () => {
    expect(changeText(12, '%', 'la semana pasada')).toBe('+12 % que la semana pasada')
    expect(changeText(-3, 'pts', 'el mes pasado')).toBe('−3 pts que el mes pasado')
    expect(changeText(0, '%', 'el mes pasado')).toBe('Igual que el mes pasado')
    expect(changeText(null, '%', 'el mes pasado')).toBeUndefined()
  })
})

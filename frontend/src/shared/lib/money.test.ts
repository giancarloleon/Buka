import { formatMoney, inputToMinor, minorToInput } from './money'

describe('money', () => {
  it('convierte texto a unidad mínima sin errores de coma flotante', () => {
    expect(inputToMinor('25', 'PEN')).toBe(2500)
    expect(inputToMinor('25,5', 'PEN')).toBe(2550)
    expect(inputToMinor('0.29', 'PEN')).toBe(29)
    expect(inputToMinor('19.99', 'USD')).toBe(1999)
  })

  it('respeta los decimales de cada moneda', () => {
    expect(inputToMinor('15000', 'CLP')).toBe(15000)
    expect(inputToMinor('15000.5', 'CLP')).toBeNull()
    expect(inputToMinor('1.234', 'PEN')).toBeNull()
  })

  it('rechaza textos que no son importes', () => {
    for (const raw of ['', 'abc', '-5', '1.2.3', '1e3']) {
      expect(inputToMinor(raw, 'PEN')).toBeNull()
    }
  })

  it('formatea y prepara valores para editar', () => {
    expect(minorToInput(2550, 'PEN')).toBe('25.50')
    expect(minorToInput(15000, 'CLP')).toBe('15000')
    expect(formatMoney(2550, 'PEN')).toMatch(/25,50/)
  })
})

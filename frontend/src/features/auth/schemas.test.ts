import { registerSchema, resetPasswordSchema, slugify } from './schemas'

describe('slugify', () => {
  it.each([
    ['Barbería Centro', 'barberia-centro'],
    ['  El Corte Fino!! ', 'el-corte-fino'],
    ['Peluquería Ñandú & Co.', 'peluqueria-nandu-co'],
    ['---', ''],
  ])('%s → %s', (input, expected) => {
    expect(slugify(input)).toBe(expected)
  })

  it('no supera 63 caracteres ni termina en guion', () => {
    const slug = slugify(`${'a'.repeat(62)} b`)
    expect(slug.length).toBeLessThanOrEqual(63)
    expect(slug.endsWith('-')).toBe(false)
  })
})

describe('registerSchema', () => {
  const valid = {
    full_name: 'Ana',
    email: 'ana@example.com',
    password: '12345678',
    business_name: 'Barbería',
    business_slug: 'barberia',
    business_type: 'barbershop',
    timezone: 'America/Lima',
    currency: 'PEN',
  }

  it('acepta datos válidos', () => {
    expect(registerSchema.safeParse(valid).success).toBe(true)
  })

  it('rechaza slugs que el backend también rechazaría', () => {
    for (const slug of ['ab', '-abc', 'abc-', 'ABC', 'a_b']) {
      expect(registerSchema.safeParse({ ...valid, business_slug: slug }).success).toBe(false)
    }
  })
})

describe('resetPasswordSchema', () => {
  it('exige que las contraseñas coincidan', () => {
    const result = resetPasswordSchema.safeParse({
      new_password: '12345678',
      confirm_password: '87654321',
    })
    expect(result.success).toBe(false)
    expect(result.error?.issues[0]?.path).toEqual(['confirm_password'])
  })
})

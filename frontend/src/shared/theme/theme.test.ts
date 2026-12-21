import { THEME_STORAGE_KEY, applyTheme, readPreference, resolveTheme, savePreference } from './theme'

afterEach(() => {
  localStorage.clear()
  document.documentElement.className = ''
})

describe('tema', () => {
  it('"system" sigue al sistema; claro y oscuro se imponen', () => {
    expect(resolveTheme('system', true)).toBe('dark')
    expect(resolveTheme('system', false)).toBe('light')
    expect(resolveTheme('light', true)).toBe('light')
    expect(resolveTheme('dark', false)).toBe('dark')
  })

  it('recuerda la preferencia y "system" no deja nada guardado', () => {
    expect(readPreference()).toBe('system')
    savePreference('dark')
    expect(localStorage.getItem(THEME_STORAGE_KEY)).toBe('dark')
    expect(readPreference()).toBe('dark')
    savePreference('system')
    expect(localStorage.getItem(THEME_STORAGE_KEY)).toBeNull()
  })

  it('ignora valores guardados no válidos', () => {
    localStorage.setItem(THEME_STORAGE_KEY, 'morado')
    expect(readPreference()).toBe('system')
  })

  it('aplica la clase dark al documento', () => {
    applyTheme('dark')
    expect(document.documentElement.classList.contains('dark')).toBe(true)
    applyTheme('light')
    expect(document.documentElement.classList.contains('dark')).toBe(false)
  })
})

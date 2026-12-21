import { type ReactNode, useEffect, useMemo, useState } from 'react'
import { ThemeContext } from './context'
import {
  type ThemePreference,
  applyTheme,
  readPreference,
  resolveTheme,
  savePreference,
  systemPrefersDark,
} from './theme'

export function ThemeProvider({ children }: { children: ReactNode }) {
  const [preference, setPreferenceState] = useState<ThemePreference>(readPreference)
  const [prefersDark, setPrefersDark] = useState(systemPrefersDark)

  // Seguir los cambios del sistema (p. ej. modo oscuro automático al anochecer).
  useEffect(() => {
    if (typeof matchMedia !== 'function') return
    const query = matchMedia('(prefers-color-scheme: dark)')
    const onChange = (e: MediaQueryListEvent) => setPrefersDark(e.matches)
    query.addEventListener('change', onChange)
    return () => query.removeEventListener('change', onChange)
  }, [])

  const resolved = resolveTheme(preference, prefersDark)
  // Aplicar la clase al <html> es sincronizar con el DOM: un efecto es lo adecuado.
  useEffect(() => applyTheme(resolved), [resolved])

  const value = useMemo(
    () => ({
      preference,
      resolved,
      setPreference: (next: ThemePreference) => {
        savePreference(next)
        setPreferenceState(next)
      },
    }),
    [preference, resolved],
  )
  return <ThemeContext.Provider value={value}>{children}</ThemeContext.Provider>
}

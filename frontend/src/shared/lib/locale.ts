/** Zona horaria del navegador; sirve como valor inicial en formularios. */
export function detectTimezone(): string {
  return Intl.DateTimeFormat().resolvedOptions().timeZone || 'UTC'
}

/** Zonas horarias IANA que conoce el navegador. */
export function timezones(): string[] {
  const list = typeof Intl.supportedValuesOf === 'function' ? Intl.supportedValuesOf('timeZone') : []
  const current = detectTimezone()
  return list.includes(current) ? list : [current, ...list]
}

/**
 * Monedas ofrecidas al registrarse. Lista corta y explícita; el backend acepta
 * cualquier código ISO 4217, así que ampliarla no requiere cambios en la API.
 */
export const currencies = [
  { code: 'USD', label: 'Dólar estadounidense' },
  { code: 'EUR', label: 'Euro' },
  { code: 'PEN', label: 'Sol peruano' },
  { code: 'MXN', label: 'Peso mexicano' },
  { code: 'COP', label: 'Peso colombiano' },
  { code: 'CLP', label: 'Peso chileno' },
  { code: 'ARS', label: 'Peso argentino' },
] as const

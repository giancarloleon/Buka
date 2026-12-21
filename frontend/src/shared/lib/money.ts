/**
 * Dinero: la API trabaja en la unidad mínima de la moneda (céntimos) para
 * evitar errores de redondeo. Aquí se convierte desde y hacia lo que ve el usuario.
 * Los decimales dependen de la moneda (PEN: 2, CLP: 0).
 */

export function fractionDigits(currency: string): number {
  try {
    return (
      new Intl.NumberFormat('es', { style: 'currency', currency }).resolvedOptions().maximumFractionDigits ??
      2
    )
  } catch {
    return 2
  }
}

export function formatMoney(minor: number, currency: string): string {
  const digits = fractionDigits(currency)
  return new Intl.NumberFormat('es', { style: 'currency', currency }).format(minor / 10 ** digits)
}

/** Valor para un input editable: 2500 (PEN) → "25.00". */
export function minorToInput(minor: number, currency: string): string {
  const digits = fractionDigits(currency)
  return (minor / 10 ** digits).toFixed(digits)
}

/**
 * Texto del usuario → unidad mínima. Acepta coma o punto decimal.
 * Devuelve `null` si no es un importe válido para esa moneda.
 */
export function inputToMinor(raw: string, currency: string): number | null {
  const digits = fractionDigits(currency)
  const normalized = raw.trim().replace(',', '.')
  const pattern = digits === 0 ? /^\d+$/ : new RegExp(`^\\d+(\\.\\d{1,${digits}})?$`)
  if (!pattern.test(normalized)) return null
  const [whole = '0', frac = ''] = normalized.split('.')
  // Aritmética de enteros sobre el texto: 0.1 + 0.2 no se cuela en los precios.
  return Number(whole) * 10 ** digits + Number(frac.padEnd(digits, '0') || '0')
}

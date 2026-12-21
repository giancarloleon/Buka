import type { FieldValues, Path, UseFormSetError } from 'react-hook-form'
import { ApiError } from '@/shared/api/client'

/**
 * Lleva los errores por campo del backend a React Hook Form y devuelve el
 * mensaje general a mostrar (o `null` si todos los errores eran de campos conocidos).
 */
export function applyServerErrors<T extends FieldValues>(
  error: unknown,
  setError: UseFormSetError<T>,
  knownFields: readonly Path<T>[],
): string | null {
  if (!(error instanceof ApiError)) return 'Ha ocurrido un error inesperado'

  let unmatched = error.fields.length === 0
  for (const { field, message } of error.fields) {
    if ((knownFields as readonly string[]).includes(field)) {
      setError(field as Path<T>, { type: 'server', message }, { shouldFocus: true })
    } else {
      unmatched = true
    }
  }
  if (!unmatched) return null
  if (error.code === 'too_many_requests') {
    return 'Demasiados intentos. Espera un momento y vuelve a probar.'
  }
  return error.message
}

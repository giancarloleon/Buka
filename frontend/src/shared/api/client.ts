/**
 * Cliente HTTP único para hablar con la API.
 *
 * - `credentials: 'include'`: la sesión viaja en cookies httpOnly, nunca en
 *   localStorage (ver SECURITY.md).
 * - Normaliza los errores del backend (`{ error: { code, message, fields } }`)
 *   en `ApiError`, para que la UI los trate de forma uniforme.
 * - Valida la respuesta con un esquema Zod: si el backend cambia el contrato,
 *   falla aquí con un error claro en lugar de propagar datos corruptos.
 */
import { z } from 'zod'

const apiErrorBodySchema = z.object({
  error: z.object({
    code: z.string(),
    message: z.string(),
    fields: z.array(z.object({ field: z.string(), message: z.string() })).optional(),
  }),
})

export type FieldError = { field: string; message: string }

export class ApiError extends Error {
  readonly status: number
  readonly code: string
  readonly fields: FieldError[]

  constructor(status: number, code: string, message: string, fields: FieldError[] = []) {
    super(message)
    this.name = 'ApiError'
    this.status = status
    this.code = code
    this.fields = fields
  }
}

const baseUrl = import.meta.env.VITE_API_URL ?? ''

type RequestOptions = Omit<RequestInit, 'body'> & { body?: unknown }

export async function apiRequest<T>(
  path: string,
  schema: z.ZodType<T>,
  { body, headers, ...init }: RequestOptions = {},
): Promise<T> {
  let response: Response
  try {
    response = await fetch(`${baseUrl}${path}`, {
      ...init,
      credentials: 'include',
      headers: {
        Accept: 'application/json',
        ...(body !== undefined ? { 'Content-Type': 'application/json' } : {}),
        ...headers,
      },
      ...(body !== undefined ? { body: JSON.stringify(body) } : {}),
    })
  } catch {
    throw new ApiError(0, 'network_error', 'No se pudo conectar con el servidor')
  }

  const payload: unknown = await response.json().catch(() => null)

  if (!response.ok) {
    const parsed = apiErrorBodySchema.safeParse(payload)
    if (parsed.success) {
      const { code, message, fields } = parsed.data.error
      throw new ApiError(response.status, code, message, fields)
    }
    throw new ApiError(response.status, 'unknown_error', `Error inesperado (${response.status})`)
  }

  const parsed = schema.safeParse(payload)
  if (!parsed.success) {
    throw new ApiError(response.status, 'invalid_response', 'Respuesta del servidor no válida')
  }
  return parsed.data
}

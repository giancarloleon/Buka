/**
 * Cliente HTTP único para hablar con la API.
 *
 * - `credentials: 'include'`: la sesión viaja en una cookie httpOnly que el JS
 *   no puede leer, nunca en localStorage (ver docs/SECURITY.md).
 * - CSRF: las mutaciones envían `X-CSRF-Token`. El token se pide una vez a
 *   `/api/v1/auth/csrf`; si el servidor lo rechaza, se renueva y se reintenta una vez.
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
const SAFE_METHODS = new Set(['GET', 'HEAD', 'OPTIONS'])

type RequestOptions = Omit<RequestInit, 'body'> & { body?: unknown }

// --- CSRF -------------------------------------------------------------------

let csrfToken: string | null = null
let csrfRequest: Promise<string> | null = null

const csrfSchema = z.object({ csrf_token: z.string().min(1) })

async function getCsrfToken(): Promise<string> {
  if (csrfToken) return csrfToken
  // Una sola petición aunque varias mutaciones arranquen a la vez.
  csrfRequest ??= rawRequest('/api/v1/auth/csrf', csrfSchema, {})
    .then(({ csrf_token }) => {
      csrfToken = csrf_token
      return csrf_token
    })
    .finally(() => {
      csrfRequest = null
    })
  return csrfRequest
}

/** Solo para tests: olvida el token CSRF en memoria. */
export function resetCsrfTokenForTests() {
  csrfToken = null
  csrfRequest = null
}

// --- Peticiones -------------------------------------------------------------

export async function apiRequest<T>(
  path: string,
  schema: z.ZodType<T>,
  options: RequestOptions = {},
): Promise<T> {
  const method = (options.method ?? 'GET').toUpperCase()
  if (SAFE_METHODS.has(method)) return rawRequest(path, schema, options)

  const withToken = async () =>
    rawRequest(path, schema, {
      ...options,
      headers: { ...options.headers, 'X-CSRF-Token': await getCsrfToken() },
    })

  try {
    return await withToken()
  } catch (error) {
    if (error instanceof ApiError && error.code === 'csrf_invalid') {
      csrfToken = null
      return withToken()
    }
    throw error
  }
}

async function rawRequest<T>(
  path: string,
  schema: z.ZodType<T>,
  { body, headers, ...init }: RequestOptions,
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

  // 204 No Content: no hay cuerpo que leer.
  const payload: unknown = response.status === 204 ? null : await response.json().catch(() => null)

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

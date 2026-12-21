import { z } from 'zod'
import { ApiError, apiRequest, resetCsrfTokenForTests } from './client'

const schema = z.object({ status: z.literal('ok') })

function json(status: number, body: unknown) {
  return new Response(JSON.stringify(body), {
    status,
    headers: { 'Content-Type': 'application/json' },
  })
}

function mockFetch(status: number, body: unknown) {
  return vi.spyOn(globalThis, 'fetch').mockImplementation(async () => json(status, body))
}

beforeEach(() => resetCsrfTokenForTests())
afterEach(() => vi.restoreAllMocks())

describe('apiRequest', () => {
  it('devuelve los datos validados', async () => {
    mockFetch(200, { status: 'ok' })
    await expect(apiRequest('/health/live', schema)).resolves.toEqual({ status: 'ok' })
  })

  it('envía cookies (credentials: include)', async () => {
    const spy = mockFetch(200, { status: 'ok' })
    await apiRequest('/health/live', schema)
    expect(spy.mock.calls[0]?.[1]?.credentials).toBe('include')
  })

  it('convierte el error del backend en ApiError', async () => {
    mockFetch(422, {
      error: {
        code: 'validation_error',
        message: 'Los datos enviados no son válidos',
        fields: [{ field: 'email', message: 'formato inválido' }],
      },
    })
    const err = await apiRequest('/x', schema).catch((e: unknown) => e)
    expect(err).toBeInstanceOf(ApiError)
    expect(err).toMatchObject({ status: 422, code: 'validation_error' })
    expect((err as ApiError).fields[0]?.field).toBe('email')
  })

  it('rechaza respuestas que no cumplen el contrato', async () => {
    mockFetch(200, { status: 'maybe' })
    await expect(apiRequest('/x', schema)).rejects.toMatchObject({ code: 'invalid_response' })
  })

  it('informa de errores de red', async () => {
    vi.spyOn(globalThis, 'fetch').mockRejectedValue(new TypeError('Failed to fetch'))
    await expect(apiRequest('/x', schema)).rejects.toMatchObject({ code: 'network_error' })
  })

  it('acepta 204 sin cuerpo', async () => {
    vi.spyOn(globalThis, 'fetch').mockImplementation(async (input) =>
      String(input).endsWith('/csrf')
        ? json(200, { csrf_token: 'tok' })
        : new Response(null, { status: 204 }),
    )
    await expect(apiRequest('/x', z.null(), { method: 'POST' })).resolves.toBeNull()
  })
})

describe('CSRF', () => {
  it('pide el token una vez y lo envía en las mutaciones', async () => {
    const spy = vi
      .spyOn(globalThis, 'fetch')
      .mockImplementation(async (input) =>
        String(input).endsWith('/api/v1/auth/csrf')
          ? json(200, { csrf_token: 'tok-1' })
          : json(200, { status: 'ok' }),
      )

    await apiRequest('/a', schema, { method: 'POST', body: {} })
    await apiRequest('/b', schema, { method: 'PATCH', body: {} })

    const urls = spy.mock.calls.map(([input]) => String(input))
    expect(urls.filter((u) => u.endsWith('/csrf'))).toHaveLength(1)
    const headers = spy.mock.calls[1]?.[1]?.headers as Record<string, string>
    expect(headers['X-CSRF-Token']).toBe('tok-1')
  })

  it('no envía token en peticiones GET', async () => {
    const spy = mockFetch(200, { status: 'ok' })
    await apiRequest('/a', schema)
    expect(spy).toHaveBeenCalledTimes(1)
  })

  it('renueva el token y reintenta una vez si el servidor lo rechaza', async () => {
    let csrfCalls = 0
    let postCalls = 0
    vi.spyOn(globalThis, 'fetch').mockImplementation(async (input) => {
      if (String(input).endsWith('/csrf')) {
        csrfCalls += 1
        return json(200, { csrf_token: `tok-${csrfCalls}` })
      }
      postCalls += 1
      return postCalls === 1
        ? json(403, { error: { code: 'csrf_invalid', message: 'x' } })
        : json(200, { status: 'ok' })
    })

    await expect(apiRequest('/a', schema, { method: 'POST' })).resolves.toEqual({ status: 'ok' })
    expect(csrfCalls).toBe(2)
    expect(postCalls).toBe(2)
  })
})

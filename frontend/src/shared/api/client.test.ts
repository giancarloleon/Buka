import { z } from 'zod'
import { ApiError, apiRequest } from './client'

const schema = z.object({ status: z.literal('ok') })

function mockFetch(status: number, body: unknown) {
  return vi.spyOn(globalThis, 'fetch').mockResolvedValue(
    new Response(JSON.stringify(body), {
      status,
      headers: { 'Content-Type': 'application/json' },
    }),
  )
}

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
})

import { QueryClient, QueryClientProvider } from '@tanstack/react-query'
import { render, screen } from '@testing-library/react'
import { ApiStatus } from './ApiStatus'

function renderWithClient() {
  const client = new QueryClient({ defaultOptions: { queries: { retry: false } } })
  return render(
    <QueryClientProvider client={client}>
      <ApiStatus />
    </QueryClientProvider>,
  )
}

afterEach(() => vi.restoreAllMocks())

describe('ApiStatus', () => {
  it('muestra "operativa" cuando la API responde', async () => {
    vi.spyOn(globalThis, 'fetch').mockResolvedValue(
      new Response(JSON.stringify({ status: 'ok' }), { status: 200 }),
    )
    renderWithClient()
    expect(await screen.findByText('API operativa')).toBeInTheDocument()
  })

  it('muestra "no disponible" cuando la API falla', async () => {
    vi.spyOn(globalThis, 'fetch').mockResolvedValue(
      new Response(
        JSON.stringify({ error: { code: 'service_unavailable', message: 'x' } }),
        { status: 503 },
      ),
    )
    renderWithClient()
    expect(await screen.findByText('API no disponible')).toBeInTheDocument()
  })
})

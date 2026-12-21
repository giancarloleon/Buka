import { QueryClient, QueryClientProvider } from '@tanstack/react-query'
import { render } from '@testing-library/react'
import { RouterProvider, createMemoryRouter } from 'react-router'
import { routes } from '@/app/router'
import { resetCsrfTokenForTests } from '@/shared/api/client'
import { ThemeProvider } from '@/shared/theme/ThemeProvider'

type Reply = { status: number; body?: unknown }
type Handler = Reply | ((body: unknown) => Reply)

/**
 * Simula la API: `routes` mapea "MÉTODO /ruta" a una respuesta. El token CSRF
 * se sirve automáticamente. Devuelve las peticiones recibidas para inspeccionarlas.
 */
export function mockApi(handlers: Record<string, Handler>) {
  resetCsrfTokenForTests()
  const calls: {
    method: string
    path: string
    query: string
    body: unknown
    headers: Record<string, string>
  }[] = []

  vi.spyOn(globalThis, 'fetch').mockImplementation(async (input, init) => {
    const url = new URL(String(input), 'http://localhost')
    const method = (init?.method ?? 'GET').toUpperCase()
    const body: unknown = typeof init?.body === 'string' ? JSON.parse(init.body) : undefined
    calls.push({
      method,
      path: url.pathname,
      query: url.search.slice(1),
      body,
      headers: (init?.headers ?? {}) as Record<string, string>,
    })

    if (url.pathname === '/api/v1/auth/csrf') {
      return Response.json({ csrf_token: 'test-csrf' })
    }
    const handler = handlers[`${method} ${url.pathname}`]
    if (!handler) {
      return Response.json({ error: { code: 'not_found', message: 'sin mock' } }, { status: 404 })
    }
    const reply = typeof handler === 'function' ? handler(body) : handler
    return reply.status === 204
      ? new Response(null, { status: 204 })
      : Response.json(reply.body ?? null, { status: reply.status })
  })

  return calls
}

/** Renderiza la app completa en la ruta indicada, con un QueryClient limpio. */
export function renderApp(path: string) {
  const queryClient = new QueryClient({
    defaultOptions: { queries: { retry: false }, mutations: { retry: false } },
  })
  const router = createMemoryRouter(routes, { initialEntries: [path] })
  render(
    <ThemeProvider>
      <QueryClientProvider client={queryClient}>
        <RouterProvider router={router} />
      </QueryClientProvider>
    </ThemeProvider>,
  )
  return { router, queryClient }
}

export const unauthorized: Reply = {
  status: 401,
  body: { error: { code: 'unauthorized', message: 'Debes iniciar sesión' } },
}

export function meReply(role: 'owner' | 'admin' | 'employee' = 'owner'): Reply {
  return {
    status: 200,
    body: {
      user: {
        id: 'u1',
        email: 'ana@example.com',
        full_name: 'Ana Pérez',
        is_superadmin: false,
        email_verified: true,
        two_factor_enabled: false,
        pending_email: null,
      },
      tenant: { id: 't1', slug: 'barberia-centro', name: 'Barbería Centro', role, employee_id: null },
    },
  }
}

import { screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { meReply, mockApi, renderApp } from '@/test/utils'

afterEach(() => {
  vi.restoreAllMocks()
  localStorage.clear()
  document.documentElement.classList.remove('dark')
})

describe('landing', () => {
  it('presenta el producto y lleva al registro', async () => {
    mockApi({})
    renderApp('/')
    expect(
      await screen.findByRole('heading', {
        level: 1,
        name: /Tu agenda llena, sin llamadas ni reservas dobles/,
      }),
    ).toBeInTheDocument()
    expect(screen.getByRole('heading', { name: 'Sin reservas dobles' })).toBeInTheDocument()
    expect(screen.getByRole('link', { name: 'Empieza ahora' })).toHaveAttribute('href', '/register')
    expect(screen.getByText('Vista de ejemplo')).toBeInTheDocument()
    expect(document.title).toBe('ReservaPro')
  })

  it('ofrece saltar al contenido', async () => {
    mockApi({})
    renderApp('/')
    expect(await screen.findByRole('link', { name: 'Saltar al contenido' })).toHaveAttribute('href', '#main')
  })
})

describe('tema', () => {
  it('el botón alterna sistema → claro → oscuro y lo recuerda', async () => {
    mockApi({})
    renderApp('/')
    const toggle = await screen.findByRole('button', { name: /Tema: el del sistema/ })
    await userEvent.click(toggle)
    expect(localStorage.getItem('rp-theme')).toBe('light')
    expect(document.documentElement.classList.contains('dark')).toBe(false)
    await userEvent.click(screen.getByRole('button', { name: /Tema: claro/ }))
    expect(localStorage.getItem('rp-theme')).toBe('dark')
    expect(document.documentElement.classList.contains('dark')).toBe(true)
  })
})

describe('panel en el móvil', () => {
  it('el menú lateral muestra la navegación y la cierra al elegir', async () => {
    mockApi({
      'GET /api/v1/auth/me': meReply('owner'),
      'GET /api/v1/auth/tenants': { status: 200, body: [] },
      'GET /api/v1/branches': { status: 200, body: [] },
    })
    const { router } = renderApp('/app')
    await userEvent.click(await screen.findByRole('button', { name: 'Abrir menú' }))
    const sheet = await screen.findByRole('dialog')
    await userEvent.click(within(sheet).getByRole('link', { name: 'Clientes' }))
    // La ruta se carga bajo demanda: la navegación termina cuando llega su código.
    await waitFor(() => expect(router.state.location.pathname).toBe('/app/customers'))
    expect(screen.queryByRole('dialog')).not.toBeInTheDocument()
    await waitFor(() => expect(document.title).toBe('Clientes · ReservaPro'))
  })
})

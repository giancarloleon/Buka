import { screen, waitFor } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { meReply, mockApi, renderApp, unauthorized } from '@/test/utils'

afterEach(() => vi.restoreAllMocks())

describe('rutas protegidas', () => {
  it('redirige a /login si no hay sesión', async () => {
    mockApi({ 'GET /api/v1/auth/me': unauthorized })
    const { router } = renderApp('/app/settings')
    expect(await screen.findByRole('heading', { name: 'Inicia sesión' })).toBeInTheDocument()
    expect(router.state.location.pathname).toBe('/login')
  })

  it('con sesión, /login lleva directamente al panel', async () => {
    mockApi({ 'GET /api/v1/auth/me': meReply() })
    const { router } = renderApp('/login')
    expect(await screen.findByRole('heading', { name: /Hola, Ana/ })).toBeInTheDocument()
    expect(router.state.location.pathname).toBe('/app')
  })
})

describe('login', () => {
  it('valida los campos antes de llamar a la API', async () => {
    const calls = mockApi({ 'GET /api/v1/auth/me': unauthorized })
    renderApp('/login')
    await userEvent.click(await screen.findByRole('button', { name: 'Entrar' }))

    expect(await screen.findByText('Introduce tu email')).toBeInTheDocument()
    expect(screen.getByText('Introduce tu contraseña')).toBeInTheDocument()
    expect(screen.getByLabelText('Email')).toHaveAttribute('aria-invalid', 'true')
    expect(calls.some((c) => c.path === '/api/v1/auth/login')).toBe(false)
  })

  it('muestra el error del servidor con credenciales incorrectas', async () => {
    mockApi({
      'GET /api/v1/auth/me': unauthorized,
      'POST /api/v1/auth/login': {
        status: 401,
        body: { error: { code: 'invalid_credentials', message: 'Email o contraseña incorrectos' } },
      },
    })
    renderApp('/login')
    await userEvent.type(await screen.findByLabelText('Email'), 'ana@example.com')
    await userEvent.type(screen.getByLabelText('Contraseña'), 'mala')
    await userEvent.click(screen.getByRole('button', { name: 'Entrar' }))

    expect(await screen.findByRole('alert')).toHaveTextContent('Email o contraseña incorrectos')
  })

  it('entra, envía el token CSRF y vuelve a la página solicitada', async () => {
    const calls = mockApi({
      'GET /api/v1/auth/me': unauthorized,
      'POST /api/v1/auth/login': meReply(),
      'GET /api/v1/tenant': {
        status: 200,
        body: {
          id: 't1',
          slug: 'barberia-centro',
          name: 'Barbería Centro',
          business_type: 'barbershop',
          timezone: 'America/Lima',
          currency: 'PEN',
          slot_interval_minutes: 15,
          min_advance_minutes: 60,
          max_advance_days: 60,
          require_booking_approval: false,
          reminders_enabled: true,
          reminder_hours_before: 24,
          notify_team: true,
          customer_change_min_hours: 0,
          customer_max_reschedules: 2,
          created_at: '2026-12-21T00:00:00Z',
          updated_at: '2026-12-21T00:00:00Z',
        },
      },
    })
    const { router } = renderApp('/app/settings')
    await userEvent.type(await screen.findByLabelText('Email'), 'ana@example.com')
    await userEvent.type(screen.getByLabelText('Contraseña'), 'una-clave-segura')
    await userEvent.click(screen.getByRole('button', { name: 'Entrar' }))

    await waitFor(() => expect(router.state.location.pathname).toBe('/app/settings'))
    const loginCall = calls.find((c) => c.path === '/api/v1/auth/login')
    expect(loginCall?.headers['X-CSRF-Token']).toBe('test-csrf')
    expect(loginCall?.body).toEqual({ email: 'ana@example.com', password: 'una-clave-segura' })
  })
})

describe('registro', () => {
  it('genera la dirección pública a partir del nombre del negocio', async () => {
    mockApi({ 'GET /api/v1/auth/me': unauthorized })
    renderApp('/register')
    await userEvent.type(await screen.findByLabelText('Nombre del negocio'), 'Barbería Ñandú')
    expect(screen.getByLabelText('Dirección de tu página de reservas')).toHaveValue('barberia-nandu')
  })

  it('muestra en su campo el conflicto de email del backend', async () => {
    mockApi({
      'GET /api/v1/auth/me': unauthorized,
      'POST /api/v1/auth/register': {
        status: 409,
        body: {
          error: {
            code: 'conflict',
            message: 'Este email ya está registrado',
            fields: [{ field: 'email', message: 'Este email ya está registrado' }],
          },
        },
      },
    })
    renderApp('/register')
    await userEvent.type(await screen.findByLabelText('Nombre completo'), 'Ana Pérez')
    await userEvent.type(screen.getByLabelText('Email'), 'ana@example.com')
    await userEvent.type(screen.getByLabelText('Contraseña'), 'una-clave-segura')
    await userEvent.type(screen.getByLabelText('Nombre del negocio'), 'Barbería Centro')
    await userEvent.click(screen.getByRole('button', { name: 'Crear cuenta' }))

    expect(await screen.findByText('Este email ya está registrado')).toBeInTheDocument()
    expect(screen.getByLabelText('Email')).toHaveAttribute('aria-invalid', 'true')
  })
})

describe('recuperación de contraseña', () => {
  it('muestra el mismo mensaje genérico tras enviar', async () => {
    mockApi({
      'GET /api/v1/auth/me': unauthorized,
      'POST /api/v1/auth/password/forgot': {
        status: 202,
        body: { message: 'Si el email está registrado, recibirás un enlace' },
      },
    })
    renderApp('/forgot-password')
    await userEvent.type(await screen.findByLabelText('Email'), 'ana@example.com')
    await userEvent.click(screen.getByRole('button', { name: 'Enviar enlace' }))
    expect(await screen.findByText(/Si el email está registrado/)).toBeInTheDocument()
  })

  it('sin token en la URL avisa de que el enlace no es válido', async () => {
    mockApi({ 'GET /api/v1/auth/me': unauthorized })
    renderApp('/reset-password')
    expect(await screen.findByRole('heading', { name: 'Enlace no válido' })).toBeInTheDocument()
  })

  it('envía el token de la URL con la nueva contraseña', async () => {
    const calls = mockApi({
      'GET /api/v1/auth/me': unauthorized,
      'POST /api/v1/auth/password/reset': { status: 204 },
    })
    renderApp('/reset-password?token=abc123')
    await userEvent.type(await screen.findByLabelText('Nueva contraseña'), 'nueva-clave-123')
    await userEvent.type(screen.getByLabelText('Repite la contraseña'), 'nueva-clave-123')
    await userEvent.click(screen.getByRole('button', { name: 'Guardar contraseña' }))

    expect(await screen.findByRole('heading', { name: 'Contraseña actualizada' })).toBeInTheDocument()
    expect(calls.find((c) => c.path === '/api/v1/auth/password/reset')?.body).toEqual({
      token: 'abc123',
      new_password: 'nueva-clave-123',
    })
  })
})

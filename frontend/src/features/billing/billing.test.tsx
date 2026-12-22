import { screen, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { meReply, mockApi, renderApp } from '@/test/utils'

const freeLimits = {
  max_active_employees: 1,
  max_monthly_bookings: 50,
  team_accounts: false,
  reminders: false,
  analytics: false,
}
const proLimits = {
  max_active_employees: null,
  max_monthly_bookings: null,
  team_accounts: true,
  reminders: true,
  analytics: true,
}

function billing(overrides: Record<string, unknown> = {}) {
  return {
    plan: 'pro',
    status: 'trialing',
    pro_until: '2027-01-04T12:00:00Z',
    trial_days_left: 14,
    limits: proLimits,
    free_limits: freeLimits,
    pro_limits: proLimits,
    usage: { active_employees: 2, bookings_this_month: 7 },
    pro_price: { amount_cents: 4900, currency: 'PEN' },
    payment_instructions: 'Yape al 999 999 999\nEnvía el comprobante a pagos@example.com',
    ...overrides,
  }
}

const expired = () => billing({ plan: 'free', status: 'expired', trial_days_left: null, limits: freeLimits })

const base = (role: 'owner' | 'admin' | 'employee' = 'owner', plan = billing()) => ({
  'GET /api/v1/auth/me': meReply(role),
  'GET /api/v1/auth/tenants': { status: 200, body: [] },
  'GET /api/v1/billing': { status: 200, body: plan },
})

afterEach(() => vi.restoreAllMocks())

describe('plan y facturación', () => {
  it('muestra la prueba, el uso, la comparación y cómo pagar', async () => {
    mockApi(base())
    renderApp('/app/billing')
    expect(await screen.findByRole('heading', { name: 'Plan y facturación' })).toBeInTheDocument()
    expect(await screen.findByText('Prueba gratuita')).toBeInTheDocument()
    expect(screen.getByText(/quedan 14 días de prueba de Pro/)).toBeInTheDocument()
    expect(screen.getByText('2 · sin límite')).toBeInTheDocument()
    expect(screen.getByText('7 · sin límite')).toBeInTheDocument()

    const table = screen.getByRole('table', { name: /Comparación/ })
    const row = within(table).getByRole('row', { name: /Reservas al mes/ })
    expect(within(row).getByText('50')).toBeInTheDocument()
    expect(within(row).getByText('Sin límite')).toBeInTheDocument()
    // Intl separa importe y moneda con un espacio duro.
    expect(within(table).getByText(/49,00\sPEN al mes/)).toBeInTheDocument()

    expect(screen.getByText('Pasar a Pro')).toBeInTheDocument()
    expect(screen.getByText(/Yape al 999 999 999/)).toBeInTheDocument()
    // Con más de 3 días de prueba no hay aviso en el panel.
    expect(screen.queryByText(/Tu prueba de Pro termina/)).not.toBeInTheDocument()
  })

  it('en Free marca los límites alcanzados', async () => {
    mockApi(base('owner', { ...expired(), usage: { active_employees: 1, bookings_this_month: 12 } }))
    renderApp('/app/billing')
    expect(await screen.findByText('Periodo terminado')).toBeInTheDocument()
    const employees = screen.getByRole('meter', { name: 'Empleados activos' })
    expect(employees).toHaveAttribute('aria-valuenow', '1')
    expect(employees).toHaveAttribute('aria-valuemax', '1')
    expect(screen.getByText('12 de 50')).toBeInTheDocument()
    expect(screen.getByText(/Has llegado al límite del plan Free/)).toBeInTheDocument()
  })

  it('Pro sin fecha de fin no pide pago', async () => {
    mockApi(base('owner', billing({ status: 'active', pro_until: null, trial_days_left: null })))
    renderApp('/app/billing')
    expect(await screen.findByText('Pro activo, sin fecha de fin.')).toBeInTheDocument()
    expect(screen.queryByText(/Pasar a Pro|Renovar Pro/)).not.toBeInTheDocument()
    expect(screen.getByText('Planes')).toBeInTheDocument()
  })

  it('avisa en todo el panel cuando la prueba está por terminar o terminó', async () => {
    mockApi(base('owner', billing({ trial_days_left: 2 })))
    const first = renderApp('/app/account')
    expect(await screen.findByText(/Tu prueba de Pro termina en 2 días/)).toBeInTheDocument()
    first.router.dispose()

    vi.restoreAllMocks()
    document.body.innerHTML = ''
    mockApi(base('admin', expired()))
    renderApp('/app/account')
    const banner = await screen.findByText(/Tu periodo Pro terminó/)
    const link = within(banner.closest('[role="status"]') as HTMLElement).getByRole('link', {
      name: 'Ver planes',
    })
    expect(link).toHaveAttribute('href', '/app/billing')
  })

  it('los empleados no ven el plan ni lo piden a la API', async () => {
    const calls = mockApi(base('employee'))
    renderApp('/app/billing')
    expect(
      await screen.findByText('Solo el propietario y los administradores pueden ver el plan del negocio.'),
    ).toBeInTheDocument()
    expect(screen.queryByRole('link', { name: 'Plan' })).not.toBeInTheDocument()
    expect(calls.some((c) => c.path === '/api/v1/billing')).toBe(false)
  })
})

describe('límites del plan en otras pantallas', () => {
  it('equipo: avisa en Free y enlaza a los planes si la API rechaza la invitación', async () => {
    mockApi({
      ...base('owner', expired()),
      'GET /api/v1/team/members': { status: 200, body: [] },
      'GET /api/v1/team/invitations': { status: 200, body: [] },
      'GET /api/v1/employees': { status: 200, body: [] },
      'POST /api/v1/team/invitations': {
        status: 402,
        body: {
          error: {
            code: 'plan_limit',
            message: 'El plan Free no incluye cuentas para tu equipo. Pasa a Pro en «Plan y facturación».',
          },
        },
      },
    })
    renderApp('/app/team')
    expect(
      await screen.findByText(/El plan Free no incluye cuentas para tu equipo\. Los miembros/),
    ).toBeInTheDocument()

    await userEvent.type(screen.getByLabelText('Email'), 'marta@example.com')
    await userEvent.click(screen.getByRole('button', { name: /Enviar invitación/ }))
    const alert = await screen.findByText(/Pasa a Pro en «Plan y facturación»/)
    const links = within(alert.closest('[role="alert"]') as HTMLElement).getAllByRole('link', {
      name: 'Ver planes',
    })
    expect(links[0]).toHaveAttribute('href', '/app/billing')
  })

  it('configuración: indica que los recordatorios son de Pro', async () => {
    mockApi({
      ...base('owner', expired()),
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
      'GET /api/v1/branches': { status: 200, body: [] },
    })
    renderApp('/app/settings')
    expect(await screen.findByText(/Tu plan actual no envía recordatorios/)).toBeInTheDocument()
  })
})

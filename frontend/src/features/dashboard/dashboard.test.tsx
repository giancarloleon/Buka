import { screen, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { startOfWeek } from '@/features/dashboard/periods'
import { addDays, todayIn } from '@/shared/lib/datetime'
import { meReply, mockApi, renderApp } from '@/test/utils'

const branch = {
  id: 'b1',
  name: 'Barbería Centro',
  address: null,
  phone: null,
  timezone: 'America/Lima',
  created_at: '2026-12-21T00:00:00Z',
  updated_at: '2026-12-21T00:00:00Z',
}
const today = todayIn('America/Lima')
/** Instante UTC de una hora local de Lima (UTC-5). */
function lima(date: string, time: string): string {
  const [y = 0, mo = 1, d = 1] = date.split('-').map(Number)
  const [h = 0, m = 0] = time.split(':').map(Number)
  return new Date(Date.UTC(y, mo - 1, d, h + 5, m)).toISOString()
}
function booking(id: string, date: string, from: string, to: string, extra: Record<string, unknown> = {}) {
  return {
    id,
    status: 'confirmed',
    starts_at: lima(date, from),
    ends_at: lima(date, to),
    branch_id: 'b1',
    timezone: 'America/Lima',
    service_id: 's1',
    service_name: 'Corte',
    employee_id: 'e1',
    employee_name: 'Luis',
    customer_id: 'c1',
    customer_name: 'Carlos Ruiz',
    customer_phone: null,
    customer_email: null,
    price_cents: 2500,
    currency: 'PEN',
    notes: null,
    cancellation_reason: null,
    cancelled_at: null,
    created_at: '2026-12-21T00:00:00Z',
    updated_at: '2026-12-21T00:00:00Z',
    ...extra,
  }
}
const summary = {
  timezone: 'America/Lima',
  currency: 'PEN',
  from_date: today,
  to_date: today,
  totals: {
    bookings: 10,
    pending: 1,
    confirmed: 4,
    completed: 3,
    cancelled: 1,
    no_show: 1,
    revenue_completed_cents: 7500,
    revenue_expected_cents: 12500,
    new_customers: 4,
  },
  by_day: [
    { date: '2027-01-04', bookings: 3, revenue_cents: 7500 },
    { date: '2027-01-05', bookings: 0, revenue_cents: 0 },
  ],
  by_service: [{ id: 's1', name: 'Corte', bookings: 8, revenue_cents: 20000 }],
  by_employee: [{ id: 'e1', name: 'Luis', bookings: 8, revenue_cents: 20000 }],
}

const base = (role: 'owner' | 'employee', bookings: unknown[] = []) => ({
  'GET /api/v1/auth/me': meReply(role),
  'GET /api/v1/branches': { status: 200, body: [branch] },
  'GET /api/v1/bookings': { status: 200, body: bookings },
  'GET /api/v1/dashboard/summary': { status: 200, body: summary },
  'GET /api/v1/employees': { status: 200, body: [] },
  'GET /api/v1/branches/b1/hours': {
    status: 200,
    body: { intervals: [{ weekday: 1, opens_at: '09:00', closes_at: '20:00' }] },
  },
})

afterEach(() => vi.restoreAllMocks())

describe('inicio del panel', () => {
  it('el propietario ve los indicadores, la gráfica y los rankings', async () => {
    const calls = mockApi(base('owner'))
    renderApp('/app')
    expect(await screen.findByText('Ingresos realizados')).toBeInTheDocument()
    const realized = screen.getByText('Ingresos realizados').parentElement as HTMLElement
    expect(within(realized).getByText(/75,00/)).toBeInTheDocument()
    expect(screen.getByText('10 %')).toBeInTheDocument() // cancelaciones 1/10
    expect(screen.getByText('25 %')).toBeInTheDocument() // no presentados 1/(3+1)
    // La gráfica tiene su tabla equivalente.
    expect(screen.getByRole('table', { name: 'Reservas e ingresos por día' })).toBeInTheDocument()
    expect(screen.getByRole('region', { name: 'Servicios más reservados' })).toHaveTextContent('Corte')

    // Cambiar de periodo pide otro rango.
    await userEvent.click(screen.getByRole('radio', { name: 'Últimos 30 días' }))
    const queries = calls.filter((c) => c.path === '/api/v1/dashboard/summary').map((c) => c.query)
    expect(queries.at(-1)).toBe(`from_date=${addDays(today, -29)}&to_date=${today}`)
  })

  it('un empleado ve las citas de hoy pero no los ingresos', async () => {
    const employeeMe = meReply('employee')
    ;(employeeMe.body as { tenant: { employee_id: string | null } }).tenant.employee_id = 'e1'
    const calls = mockApi({
      ...base('employee', [booking('b1', today, '23:00', '23:30')]),
      'GET /api/v1/auth/me': employeeMe,
    })
    renderApp('/app')
    expect(await screen.findByText('1 cita hoy · 1 por atender')).toBeInTheDocument()
    expect(screen.getByText('Carlos Ruiz')).toBeInTheDocument()
    expect(screen.queryByText('Indicadores')).not.toBeInTheDocument()
    expect(calls.some((c) => c.path === '/api/v1/dashboard/summary')).toBe(false)
  })
})

it('una cuenta de empleado sin ficha vinculada ve un aviso en lugar de reservas', async () => {
  const calls = mockApi(base('employee'))
  renderApp('/app')
  expect(await screen.findByText(/no está vinculada a ninguna ficha/)).toBeInTheDocument()
  expect(calls.some((c) => c.path === '/api/v1/bookings')).toBe(false)
})

describe('calendario semanal', () => {
  it('coloca cada reserva en su día y abre el detalle al pulsarla', async () => {
    const monday = startOfWeek(today)
    mockApi(
      base('owner', [
        booking('b1', monday, '10:00', '10:30'),
        booking('b2', monday, '10:00', '10:30', { customer_name: 'Ana Torres', employee_name: 'Marta' }),
        booking('b3', addDays(monday, 2), '16:00', '16:45', { customer_name: 'Pedro Salas' }),
        booking('x', monday, '11:00', '11:30', { status: 'cancelled', customer_name: 'Cancelado' }),
      ]),
    )
    renderApp('/app/calendar')
    const mondayLabel = new Intl.DateTimeFormat('es', {
      weekday: 'long',
      day: 'numeric',
      month: 'long',
      timeZone: 'UTC',
    }).format(new Date(`${monday}T12:00:00Z`))
    const mondayColumn = await screen.findByRole('region', { name: mondayLabel })
    // Las canceladas no se muestran.
    expect(await within(mondayColumn).findAllByRole('button')).toHaveLength(2)
    expect(within(mondayColumn).queryByText(/Pedro Salas/)).not.toBeInTheDocument()

    await userEvent.click(within(mondayColumn).getByRole('button', { name: /Ana Torres/ }))
    const dialog = await screen.findByRole('dialog')
    expect(within(dialog).getByText('Ana Torres')).toBeInTheDocument()
  })
})

describe('ocupación (Pro)', () => {
  const limits = (analytics: boolean) => ({
    max_active_employees: analytics ? null : 1,
    max_monthly_bookings: analytics ? null : 50,
    team_accounts: analytics,
    reminders: analytics,
    analytics,
  })
  const billing = (analytics: boolean) => ({
    status: 200,
    body: {
      plan: analytics ? 'pro' : 'free',
      status: analytics ? 'active' : 'free',
      pro_until: null,
      trial_days_left: null,
      limits: limits(analytics),
      free_limits: limits(false),
      pro_limits: limits(true),
      usage: { active_employees: 1, bookings_this_month: 3 },
      pro_price: { amount_cents: 4900, currency: 'PEN' },
      payment_instructions: null,
    },
  })
  const occupancy = {
    timezone: 'America/Lima',
    from_date: today,
    to_date: today,
    totals: { open_minutes: 360, booked_minutes: 180 },
    by_resource: [
      { id: 'e1', name: 'Luis', open_minutes: 240, booked_minutes: 120 },
      { id: 'e2', name: 'Marta', open_minutes: 120, booked_minutes: 60 },
    ],
    heatmap: [
      { weekday: 2, hour: 9, open_minutes: 120, booked_minutes: 120 },
      { weekday: 2, hour: 10, open_minutes: 120, booked_minutes: 60 },
    ],
  }

  const customersReport = {
    timezone: 'America/Lima',
    currency: 'PEN',
    from_date: today,
    to_date: today,
    customers: { active: 4, returning: 1, new: 3 },
    top_customers: [
      { id: 'c9', name: 'Los Tigres', bookings: 4, no_shows: 1, revenue_cents: 32000 },
      { id: 'c1', name: 'Carlos Ruiz', bookings: 1, no_shows: 0, revenue_cents: 8000 },
    ],
    channels: [
      { channel: 'online', bookings: 2, cancelled: 1, completed: 1, no_show: 0, revenue_cents: 8000 },
      { channel: 'panel', bookings: 2, cancelled: 0, completed: 0, no_show: 0, revenue_cents: 16000 },
      { channel: 'recurring', bookings: 4, cancelled: 0, completed: 3, no_show: 1, revenue_cents: 32000 },
    ],
  }
  const comparison = {
    currency: 'PEN',
    current: { from_date: today, to_date: today, totals: summary.totals, occupancy: occupancy.totals },
    previous: {
      from_date: today,
      to_date: today,
      totals: {
        ...summary.totals,
        bookings: 5,
        cancelled: 1,
        completed: 2,
        no_show: 0,
        revenue_completed_cents: 5000,
      },
      occupancy: { open_minutes: 360, booked_minutes: 90 },
    },
  }
  const pro = () => ({
    ...base('owner'),
    'GET /api/v1/billing': billing(true),
    'GET /api/v1/analytics/occupancy': { status: 200, body: occupancy },
    'GET /api/v1/analytics/customers': { status: 200, body: customersReport },
    'GET /api/v1/analytics/comparison': { status: 200, body: comparison },
    'GET /api/v1/analytics/bookings.csv': { status: 200, body: { csv: true } },
  })

  it('muestra el porcentaje, cada recurso y el mapa por día y hora', async () => {
    const calls = mockApi(pro())
    renderApp('/app')
    expect(await screen.findByText('3 h reservadas de 6 h abiertas')).toBeInTheDocument()
    const resources = screen.getByRole('region', { name: 'Ocupación por empleado' })
    expect(within(resources).getByText('Luis')).toBeInTheDocument()
    expect(within(resources).getAllByText('50 %')).toHaveLength(2)
    // Tabla equivalente del mapa de calor.
    const table = screen.getByRole('table', { name: 'Ocupación por día de la semana y hora' })
    expect(within(table).getByText('100 % (120 de 120 min)')).toBeInTheDocument()
    await userEvent.hover(screen.getByTestId('heat-2-10'))
    expect(screen.getByText('Martes 10:00 · 50 % ocupado (60 de 120 min)')).toBeInTheDocument()
    const q = calls.find((c) => c.path === '/api/v1/analytics/occupancy')?.query
    expect(q).toBe(`from_date=${startOfWeek(today)}&to_date=${addDays(startOfWeek(today), 6)}`)
  })

  it('muestra quién repite, los mejores clientes y el canal', async () => {
    mockApi(pro())
    renderApp('/app')
    const repeat = (await screen.findByText('Repiten')).parentElement as HTMLElement
    expect(within(repeat).getByText('25 %')).toBeInTheDocument()
    const top = screen.getByRole('region', { name: 'Mejores clientes' })
    expect(within(top).getByRole('link', { name: 'Los Tigres' })).toHaveAttribute('href', '/app/customers/c9')
    expect(within(top).getByText('1 sin presentarse')).toBeInTheDocument()
    const channels = screen.getByRole('region', { name: 'Reservas por canal' })
    expect(within(channels).getByText('Reservas fijas')).toBeInTheDocument()
    expect(within(channels).getByText(/50 % canceladas · 0 % no se presentaron/)).toBeInTheDocument()
    expect(within(channels).getByText(/0 % canceladas · 25 % no se presentaron/)).toBeInTheDocument()
    // Sin citas pasadas no se calcula el % de no presentados.
    expect(within(channels).getByText(/^0 % canceladas · 160,00/)).toBeInTheDocument()
  })

  it('compara cada indicador con el periodo anterior', async () => {
    const calls = mockApi(pro())
    renderApp('/app')
    const tile = async (label: string) =>
      (await screen.findByText(label, { selector: 'dt' })).parentElement as HTMLElement
    // Reservas: 9 frente a 4 (sin canceladas).
    expect(await within(await tile('Reservas')).findByText('+125 % que la semana pasada')).toBeInTheDocument()
    expect(
      within(await tile('Ingresos realizados')).getByText('+50 % que la semana pasada'),
    ).toBeInTheDocument()
    expect(within(await tile('Cancelaciones')).getByText('−10 pts que la semana pasada')).toBeInTheDocument()
    expect(
      within(await tile('No se presentaron')).getByText('+25 pts que la semana pasada'),
    ).toBeInTheDocument()
    expect(within(await tile('Clientes nuevos')).getByText('Igual que la semana pasada')).toBeInTheDocument()
    // La ocupación también: 50 % frente a 25 %.
    expect(
      screen.getByText('+25 pts que la semana pasada', { selector: 'section p, div p' }),
    ).toBeInTheDocument()
    const monday = startOfWeek(today)
    const q = calls.find((c) => c.path === '/api/v1/analytics/comparison')?.query
    expect(q).toBe(
      `from_date=${monday}&to_date=${addDays(monday, 6)}` +
        `&previous_from=${addDays(monday, -7)}&previous_to=${addDays(monday, -1)}`,
    )
  })

  it('exporta las reservas del periodo en CSV', async () => {
    const created = vi.spyOn(URL, 'createObjectURL').mockReturnValue('blob:csv')
    vi.spyOn(URL, 'revokeObjectURL').mockImplementation(() => {})
    const click = vi.spyOn(HTMLAnchorElement.prototype, 'click').mockImplementation(() => {})
    const calls = mockApi(pro())
    renderApp('/app')
    await userEvent.click(await screen.findByRole('button', { name: 'Exportar CSV' }))
    await vi.waitFor(() => expect(click).toHaveBeenCalledTimes(1))
    expect(created).toHaveBeenCalledTimes(1)
    const monday = startOfWeek(today)
    const q = calls.find((c) => c.path === '/api/v1/analytics/bookings.csv')?.query
    expect(q).toBe(`from_date=${monday}&to_date=${addDays(monday, 6)}`)
  })

  it('avisa si no se puede exportar', async () => {
    mockApi({
      ...pro(),
      'GET /api/v1/analytics/bookings.csv': {
        status: 402,
        body: { error: { code: 'plan_limit', message: 'El plan Free no incluye la analítica avanzada.' } },
      },
    })
    renderApp('/app')
    await userEvent.click(await screen.findByRole('button', { name: 'Exportar CSV' }))
    expect(await screen.findByText('No se pudo exportar el CSV. Inténtalo de nuevo.')).toBeInTheDocument()
  })

  it('en Free invita a pasar a Pro y no pide la ocupación', async () => {
    const calls = mockApi({ ...base('owner'), 'GET /api/v1/billing': billing(false) })
    renderApp('/app')
    expect(await screen.findAllByText('Disponible en el plan Pro.')).toHaveLength(2)
    for (const link of screen.getAllByRole('link', { name: 'Ver planes' })) {
      expect(link).toHaveAttribute('href', '/app/billing')
    }
    expect(screen.getByText('Clientes y canales')).toBeInTheDocument()
    expect(screen.queryByRole('button', { name: 'Exportar CSV' })).not.toBeInTheDocument()
    expect(screen.queryByText(/que la semana pasada/)).not.toBeInTheDocument()
    expect(calls.some((c) => c.path.startsWith('/api/v1/analytics/'))).toBe(false)
  })
})

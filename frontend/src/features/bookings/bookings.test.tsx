import { screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { todayIn } from '@/shared/lib/datetime'
import { meReply, mockApi, renderApp } from '@/test/utils'

const tenant = {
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
}
const branch = {
  id: 'b1',
  name: 'Barbería Centro',
  address: null,
  phone: null,
  timezone: 'America/Lima',
  created_at: '2026-12-21T00:00:00Z',
  updated_at: '2026-12-21T00:00:00Z',
}
const corte = {
  id: 's1',
  name: 'Corte',
  description: null,
  price_cents: 2500,
  duration_minutes: 30,
  buffer_minutes: 0,
  is_active: true,
  employee_ids: ['e1'],
  created_at: '2026-12-21T00:00:00Z',
  updated_at: '2026-12-21T00:00:00Z',
}
const luis = {
  id: 'e1',
  branch_id: 'b1',
  user_id: null,
  display_name: 'Luis',
  email: null,
  phone: null,
  is_active: true,
  service_ids: ['s1'],
  created_at: '2026-12-21T00:00:00Z',
  updated_at: '2026-12-21T00:00:00Z',
}

const today = todayIn('America/Lima')
/** Instante UTC de una hora local de Lima (UTC-5, sin cambio de hora). */
function lima(date: string, time: string): string {
  const [y = 0, mo = 1, d = 1] = date.split('-').map(Number)
  const [h = 0, m = 0] = time.split(':').map(Number)
  // Date.UTC cuenta los meses desde 0.
  return new Date(Date.UTC(y, mo - 1, d, h + 5, m)).toISOString()
}

function booking(overrides: Record<string, unknown> = {}) {
  const starts = lima('2099-01-04', '09:00')
  return {
    id: 'bk1',
    status: 'confirmed',
    starts_at: starts,
    ends_at: lima('2099-01-04', '09:30'),
    branch_id: 'b1',
    timezone: 'America/Lima',
    service_id: 's1',
    service_name: 'Corte',
    employee_id: 'e1',
    employee_name: 'Luis',
    customer_id: 'c1',
    customer_name: 'Carlos Ruiz',
    customer_phone: '+51 999',
    customer_email: null,
    price_cents: 2500,
    currency: 'PEN',
    notes: null,
    cancellation_reason: null,
    cancelled_at: null,
    created_at: '2026-12-21T00:00:00Z',
    updated_at: '2026-12-21T00:00:00Z',
    ...overrides,
  }
}

const base = (bookings: unknown[] = []) => ({
  'GET /api/v1/auth/me': meReply('owner'),
  'GET /api/v1/tenant': { status: 200, body: tenant },
  'GET /api/v1/branches': { status: 200, body: [branch] },
  'GET /api/v1/services': { status: 200, body: [corte] },
  'GET /api/v1/employees': { status: 200, body: [luis] },
  'GET /api/v1/customers': { status: 200, body: [] },
  'GET /api/v1/bookings': { status: 200, body: bookings },
  'GET /api/v1/availability': {
    status: 200,
    body: {
      date: today,
      timezone: 'America/Lima',
      slots: [
        { starts_at: lima(today, '15:00'), ends_at: lima(today, '15:30'), employee_ids: ['e1'] },
        { starts_at: lima(today, '15:30'), ends_at: lima(today, '16:00'), employee_ids: ['e1'] },
      ],
    },
  },
})

afterEach(() => vi.restoreAllMocks())

describe('agenda', () => {
  it('muestra solo las reservas del día local, agrupadas por empleado', async () => {
    mockApi(
      base([
        booking({ id: 'a', starts_at: lima(today, '10:00'), ends_at: lima(today, '10:30') }),
        // Mañana en Lima: no debe aparecer aunque venga en el rango pedido.
        booking({ id: 'b', customer_name: 'Otro', starts_at: lima('2099-01-01', '10:00') }),
      ]),
    )
    renderApp('/app/agenda')
    const section = await screen.findByRole('region', { name: /Luis · 1 reservas/ })
    expect(within(section).getByText('Carlos Ruiz')).toBeInTheDocument()
    expect(within(section).getByText('10:00 – 10:30')).toBeInTheDocument()
    expect(screen.queryByText('Otro')).not.toBeInTheDocument()
  })

  it('crea una reserva con una hora libre y un cliente nuevo', async () => {
    const calls = mockApi({
      ...base(),
      'POST /api/v1/bookings': { status: 201, body: booking() },
    })
    renderApp('/app/agenda')
    await userEvent.click(await screen.findByRole('button', { name: 'Nueva reserva' }))
    const dialog = await screen.findByRole('dialog')

    await userEvent.click(await within(dialog).findByRole('radio', { name: '15:30' }))
    await userEvent.click(within(dialog).getByRole('radio', { name: 'Nuevo cliente' }))
    await userEvent.type(within(dialog).getByLabelText('Nombre del cliente'), 'Ana Torres')
    await userEvent.type(within(dialog).getByLabelText('Teléfono'), '+51 988')
    await userEvent.click(within(dialog).getByRole('button', { name: 'Reservar' }))

    await waitFor(() =>
      expect(calls.some((c) => c.method === 'POST' && c.path === '/api/v1/bookings')).toBe(true),
    )
    expect(calls.find((c) => c.method === 'POST' && c.path === '/api/v1/bookings')?.body).toEqual({
      service_id: 's1',
      starts_at: `${today}T15:30`,
      customer: { full_name: 'Ana Torres', phone: '+51 988', email: '' },
    })
  })

  it('muestra el conflicto si otro cliente tomó el hueco', async () => {
    mockApi({
      ...base(),
      'POST /api/v1/bookings': {
        status: 409,
        body: {
          error: {
            code: 'conflict',
            message: 'Ese horario ya no está disponible',
            fields: [{ field: 'starts_at', message: 'Ese horario ya no está disponible' }],
          },
        },
      },
    })
    renderApp('/app/agenda')
    await userEvent.click(await screen.findByRole('button', { name: 'Nueva reserva' }))
    const dialog = await screen.findByRole('dialog')
    await userEvent.click(await within(dialog).findByRole('radio', { name: '15:00' }))
    await userEvent.click(within(dialog).getByRole('radio', { name: 'Nuevo cliente' }))
    await userEvent.type(within(dialog).getByLabelText('Nombre del cliente'), 'Ana')
    await userEvent.click(within(dialog).getByRole('button', { name: 'Reservar' }))

    expect(await within(dialog).findByRole('alert')).toHaveTextContent('Ese horario ya no está disponible')
  })

  it('valida antes de enviar: hora y cliente obligatorios', async () => {
    const calls = mockApi(base())
    renderApp('/app/agenda')
    await userEvent.click(await screen.findByRole('button', { name: 'Nueva reserva' }))
    const dialog = await screen.findByRole('dialog')
    await userEvent.click(within(dialog).getByRole('button', { name: 'Reservar' }))
    expect(await within(dialog).findByText('Elige una hora')).toBeInTheDocument()
    expect(within(dialog).getByText('Elige un cliente o crea uno nuevo')).toBeInTheDocument()
    expect(calls.some((c) => c.method === 'POST')).toBe(false)
  })

  it('confirma una pendiente y cancela con motivo', async () => {
    const pending = booking({
      status: 'pending',
      starts_at: lima(today, '23:00'),
      ends_at: lima(today, '23:30'),
    })
    const calls = mockApi({
      ...base([pending]),
      'POST /api/v1/bookings/bk1/status': (body) => ({
        status: 200,
        body: { ...pending, ...(body as object) },
      }),
    })
    renderApp('/app/agenda')
    await userEvent.click(await screen.findByRole('button', { name: 'Confirmar' }))
    await waitFor(() => expect(calls.some((c) => c.path === '/api/v1/bookings/bk1/status')).toBe(true))
    expect(calls.find((c) => c.path === '/api/v1/bookings/bk1/status')?.body).toEqual({ status: 'confirmed' })

    await userEvent.click(screen.getByRole('button', { name: 'Cancelar reserva de Carlos Ruiz' }))
    const dialog = await screen.findByRole('dialog')
    await userEvent.type(within(dialog).getByLabelText('Motivo (opcional)'), 'Llamó para anular')
    await userEvent.click(within(dialog).getByRole('button', { name: 'Cancelar reserva' }))
    await waitFor(() =>
      expect(calls.filter((c) => c.path === '/api/v1/bookings/bk1/status').at(-1)?.body).toEqual({
        status: 'cancelled',
        reason: 'Llamó para anular',
      }),
    )
  })
})

describe('clientes', () => {
  const lucia = {
    id: 'c1',
    full_name: 'Lucía Gómez',
    email: 'lucia@example.com',
    phone: '+51 977',
    notes: 'Prefiere tijera',
    bookings_count: 2,
    last_booking_at: null,
    created_at: '2026-12-21T00:00:00Z',
    updated_at: '2026-12-21T00:00:00Z',
  }

  it('busca clientes por texto', async () => {
    const calls = mockApi({ ...base(), 'GET /api/v1/customers': { status: 200, body: [lucia] } })
    renderApp('/app/customers')
    expect(await screen.findByText('Lucía Gómez')).toBeInTheDocument()
    expect(screen.getByText('2 reservas')).toBeInTheDocument()
    await userEvent.type(screen.getByLabelText('Buscar clientes'), 'luc')
    await waitFor(() =>
      expect(calls.some((c) => c.path === '/api/v1/customers' && c.query === 'q=luc')).toBe(true),
    )
  })

  it('muestra la ficha con próximas reservas e historial', async () => {
    mockApi({
      ...base([
        booking({
          id: 'past',
          starts_at: '2020-01-04T14:00:00Z',
          ends_at: '2020-01-04T14:30:00Z',
          status: 'completed',
        }),
        booking({ id: 'next' }),
      ]),
      'GET /api/v1/customers/c1': { status: 200, body: lucia },
    })
    renderApp('/app/customers/c1')
    expect(await screen.findByRole('heading', { name: 'Lucía Gómez' })).toBeInTheDocument()
    expect(screen.getByText('Prefiere tijera')).toBeInTheDocument()
    expect(await screen.findByText('Completada')).toBeInTheDocument()
    expect(screen.getByText('Confirmada')).toBeInTheDocument()
  })
})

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

const base = (role: 'owner' | 'employee' = 'owner') => ({
  'GET /api/v1/auth/me': meReply(role),
  'GET /api/v1/tenant': { status: 200, body: tenant },
  'GET /api/v1/branches': { status: 200, body: [branch] },
  'GET /api/v1/services': { status: 200, body: [corte] },
  'GET /api/v1/employees/e1': { status: 200, body: luis },
  'GET /api/v1/employees/e1/schedule': { status: 200, body: { intervals: [], uses_business_hours: true } },
  'GET /api/v1/time-blocks': { status: 200, body: [] },
  'GET /api/v1/availability': {
    status: 200,
    body: {
      date: '2027-01-04',
      timezone: 'America/Lima',
      slots: [
        // 14:00 UTC = 09:00 en Lima
        { starts_at: '2027-01-04T14:00:00Z', ends_at: '2027-01-04T14:30:00Z', employee_ids: ['e1'] },
        { starts_at: '2027-01-04T14:15:00Z', ends_at: '2027-01-04T14:45:00Z', employee_ids: ['e1'] },
      ],
    },
  },
})

afterEach(() => vi.restoreAllMocks())

describe('horario y disponibilidad del empleado', () => {
  it('muestra las horas disponibles en la zona de la sucursal', async () => {
    const calls = mockApi(base())
    renderApp('/app/employees/e1')
    expect(await screen.findByRole('heading', { name: 'Luis' })).toBeInTheDocument()
    const list = await screen.findByRole('list', { name: 'Horas disponibles' })
    expect(
      within(list)
        .getAllByRole('listitem')
        .map((li) => li.textContent),
    ).toEqual(['09:00', '09:15'])

    const query = calls.find((c) => c.path === '/api/v1/availability')
    expect(query).toBeDefined()
  })

  it('indica que usa el horario del local y guarda un horario propio', async () => {
    const calls = mockApi({
      ...base(),
      'PUT /api/v1/employees/e1/schedule': (body) => ({
        status: 200,
        body: { ...(body as object), uses_business_hours: false },
      }),
    })
    renderApp('/app/employees/e1')
    expect(await screen.findByText(/Ahora trabaja en el horario del local/)).toBeInTheDocument()

    await userEvent.click(await screen.findByRole('switch', { name: 'Lunes: horario del local' }))
    await userEvent.click(screen.getByRole('button', { name: 'Guardar horario' }))

    await waitFor(() => expect(calls.some((c) => c.method === 'PUT')).toBe(true))
    expect(calls.find((c) => c.method === 'PUT')?.body).toEqual({
      intervals: [{ weekday: 1, opens_at: '09:00', closes_at: '19:00' }],
    })
  })

  it('crea un bloqueo de todo el día enviando hora local y el empleado', async () => {
    const calls = mockApi({
      ...base(),
      'POST /api/v1/time-blocks': {
        status: 201,
        body: {
          id: 'tb1',
          branch_id: 'b1',
          employee_id: 'e1',
          starts_at: '2027-01-04T05:00:00Z',
          ends_at: '2027-01-05T05:00:00Z',
          reason: 'Médico',
          created_at: '2026-12-21T00:00:00Z',
        },
      },
    })
    renderApp('/app/employees/e1')
    await userEvent.type(await screen.findByLabelText('Motivo (opcional)'), 'Médico')
    await userEvent.click(screen.getByRole('button', { name: 'Añadir bloqueo' }))

    await waitFor(() =>
      expect(calls.some((c) => c.method === 'POST' && c.path === '/api/v1/time-blocks')).toBe(true),
    )
    const today = todayIn('America/Lima')
    expect(calls.find((c) => c.method === 'POST')?.body).toMatchObject({
      employee_id: 'e1',
      starts_at: `${today}T00:00`,
      reason: 'Médico',
    })
  })

  it('un empleado ve su horario y bloqueos sin poder editarlos', async () => {
    mockApi(base('employee'))
    renderApp('/app/employees/e1')
    expect(await screen.findByRole('heading', { name: 'Luis' })).toBeInTheDocument()
    expect(await screen.findByRole('switch', { name: 'Lunes: horario del local' })).toBeDisabled()
    expect(screen.queryByRole('button', { name: 'Añadir bloqueo' })).not.toBeInTheDocument()
    expect(screen.queryByRole('button', { name: 'Guardar horario' })).not.toBeInTheDocument()
  })
})

describe('configuración de reservas', () => {
  it('guarda el intervalo y la antelación', async () => {
    const calls = mockApi({
      ...base(),
      'GET /api/v1/branches/b1/hours': { status: 200, body: { intervals: [] } },
      'PATCH /api/v1/tenant': (body) => ({ status: 200, body: { ...tenant, ...(body as object) } }),
    })
    renderApp('/app/settings')
    await userEvent.selectOptions(await screen.findByLabelText('Horas de inicio cada'), '30')
    await userEvent.selectOptions(screen.getByLabelText('Antelación mínima'), '120')

    const card = screen
      .getByText('Reservas', { selector: '[data-slot="card-title"]' })
      .closest('[data-slot="card"]') as HTMLElement
    await userEvent.click(within(card).getByRole('button', { name: 'Guardar' }))

    await waitFor(() => expect(calls.some((c) => c.method === 'PATCH')).toBe(true))
    expect(calls.find((c) => c.method === 'PATCH')?.body).toEqual({
      slot_interval_minutes: 30,
      min_advance_minutes: 120,
      max_advance_days: 60,
      require_booking_approval: false,
      customer_change_min_hours: 0,
      customer_max_reschedules: 2,
      max_public_slots: 1,
    })
  })
})

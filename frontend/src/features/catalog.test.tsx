import { screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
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
  name: 'Corte clásico',
  description: null,
  price_cents: 2500,
  duration_minutes: 30,
  buffer_minutes: 10,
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
  email: 'luis@example.com',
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
  'GET /api/v1/employees': { status: 200, body: [luis] },
})

afterEach(() => vi.restoreAllMocks())

describe('servicios', () => {
  it('lista los servicios con precio en la moneda del negocio', async () => {
    mockApi(base())
    renderApp('/app/services')
    expect(await screen.findByText('Corte clásico')).toBeInTheDocument()
    expect(await screen.findByText(/25,00/)).toBeInTheDocument()
    expect(screen.getByText(/30 min \+ 10 limpieza/)).toBeInTheDocument()
    expect(screen.getByText('1 empleado')).toBeInTheDocument()
  })

  it('crea un servicio convirtiendo el precio a céntimos', async () => {
    const calls = mockApi({
      ...base(),
      'GET /api/v1/services': { status: 200, body: [] },
      'POST /api/v1/services': (body) => ({ status: 201, body: { ...corte, ...(body as object), id: 's2' } }),
    })
    renderApp('/app/services')
    await userEvent.click(await screen.findByRole('button', { name: 'Nuevo servicio' }))

    const dialog = await screen.findByRole('dialog')
    await userEvent.type(within(dialog).getByLabelText('Nombre'), 'Barba')
    await userEvent.type(within(dialog).getByLabelText('Precio (PEN)'), '15,50')
    await userEvent.clear(within(dialog).getByLabelText('Duración (min)'))
    await userEvent.type(within(dialog).getByLabelText('Duración (min)'), '20')
    await userEvent.click(within(dialog).getByRole('button', { name: 'Guardar' }))

    await waitFor(() =>
      expect(calls.some((c) => c.method === 'POST' && c.path === '/api/v1/services')).toBe(true),
    )
    expect(calls.find((c) => c.method === 'POST' && c.path === '/api/v1/services')?.body).toEqual({
      name: 'Barba',
      description: '',
      price_cents: 1550,
      duration_minutes: 20,
      buffer_minutes: 0,
      is_active: true,
    })
  })

  it('valida el precio antes de enviar', async () => {
    const calls = mockApi(base())
    renderApp('/app/services')
    await userEvent.click(await screen.findByRole('button', { name: 'Nuevo servicio' }))
    const dialog = await screen.findByRole('dialog')
    await userEvent.type(within(dialog).getByLabelText('Nombre'), 'Barba')
    await userEvent.type(within(dialog).getByLabelText('Precio (PEN)'), 'gratis')
    await userEvent.click(within(dialog).getByRole('button', { name: 'Guardar' }))

    expect(await within(dialog).findByText('Importe no válido')).toBeInTheDocument()
    expect(calls.some((c) => c.method === 'POST' && c.path === '/api/v1/services')).toBe(false)
  })

  it('pide confirmación antes de eliminar', async () => {
    const calls = mockApi({ ...base(), 'DELETE /api/v1/services/s1': { status: 204 } })
    renderApp('/app/services')
    await userEvent.click(await screen.findByRole('button', { name: 'Eliminar Corte clásico' }))
    expect(calls.some((c) => c.method === 'DELETE')).toBe(false)

    const confirm = await screen.findByRole('alertdialog')
    await userEvent.click(within(confirm).getByRole('button', { name: 'Eliminar' }))
    await waitFor(() =>
      expect(calls.some((c) => c.method === 'DELETE' && c.path === '/api/v1/services/s1')).toBe(true),
    )
  })

  it('un empleado ve el catálogo sin acciones de edición', async () => {
    mockApi(base('employee'))
    renderApp('/app/services')
    expect(await screen.findByText('Corte clásico')).toBeInTheDocument()
    expect(screen.queryByRole('button', { name: 'Nuevo servicio' })).not.toBeInTheDocument()
    expect(screen.queryByRole('button', { name: /Eliminar/ })).not.toBeInTheDocument()
  })
})

describe('empleados', () => {
  it('muestra los servicios de cada empleado', async () => {
    mockApi(base())
    renderApp('/app/employees')
    expect(await screen.findByText('Luis')).toBeInTheDocument()
    expect(await screen.findByText('Corte clásico')).toBeInTheDocument()
  })

  it('crea un empleado en la sucursal principal con sus servicios', async () => {
    const calls = mockApi({
      ...base(),
      'GET /api/v1/employees': { status: 200, body: [] },
      'POST /api/v1/employees': (body) => ({ status: 201, body: { ...luis, ...(body as object), id: 'e2' } }),
    })
    renderApp('/app/employees')
    await userEvent.click(await screen.findByRole('button', { name: 'Nuevo empleado' }))
    const dialog = await screen.findByRole('dialog')
    await userEvent.type(within(dialog).getByLabelText('Nombre visible'), 'Marta')
    await userEvent.click(within(dialog).getByLabelText('Corte clásico'))
    await userEvent.click(within(dialog).getByRole('button', { name: 'Guardar' }))

    await waitFor(() =>
      expect(calls.some((c) => c.method === 'POST' && c.path === '/api/v1/employees')).toBe(true),
    )
    expect(calls.find((c) => c.method === 'POST' && c.path === '/api/v1/employees')?.body).toMatchObject({
      branch_id: 'b1',
      display_name: 'Marta',
      service_ids: ['s1'],
      is_active: true,
    })
  })
})

describe('horario de atención', () => {
  it('guarda la semana y muestra en su tramo el error del servidor', async () => {
    const calls = mockApi({
      ...base(),
      'GET /api/v1/branches/b1/hours': {
        status: 200,
        body: { intervals: [{ weekday: 1, opens_at: '09:00', closes_at: '19:00' }] },
      },
      'PUT /api/v1/branches/b1/hours': {
        status: 422,
        body: {
          error: {
            code: 'validation_error',
            message: 'Los datos enviados no son válidos',
            fields: [{ field: 'intervals[1]', message: 'Se solapa con otro tramo del mismo día' }],
          },
        },
      },
    })
    renderApp('/app/settings')

    // Martes cerrado → se abre con el horario por defecto.
    await userEvent.click(await screen.findByRole('switch', { name: 'Martes: cerrado' }))
    await userEvent.click(screen.getByRole('button', { name: 'Guardar horario' }))

    await waitFor(() => expect(calls.some((c) => c.method === 'PUT')).toBe(true))
    expect(calls.find((c) => c.method === 'PUT')?.body).toEqual({
      intervals: [
        { weekday: 1, opens_at: '09:00', closes_at: '19:00' },
        { weekday: 2, opens_at: '09:00', closes_at: '19:00' },
      ],
    })
    expect(await screen.findByText('Se solapa con otro tramo del mismo día')).toBeInTheDocument()
    expect(screen.getByLabelText('Martes, tramo 1: apertura')).toHaveAttribute('aria-invalid', 'true')
  })

  it('valida en el cliente un tramo invertido sin llamar a la API', async () => {
    const calls = mockApi({
      ...base(),
      'GET /api/v1/branches/b1/hours': {
        status: 200,
        body: { intervals: [{ weekday: 1, opens_at: '09:00', closes_at: '19:00' }] },
      },
    })
    renderApp('/app/settings')
    const closes = await screen.findByLabelText('Lunes, tramo 1: cierre')
    await userEvent.clear(closes)
    await userEvent.type(closes, '08:00')
    await userEvent.click(screen.getByRole('button', { name: 'Guardar horario' }))

    expect(await screen.findByText('La apertura debe ser anterior al cierre')).toBeInTheDocument()
    expect(calls.some((c) => c.method === 'PUT')).toBe(false)
  })
})

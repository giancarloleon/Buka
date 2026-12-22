import { screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { vocabularyFor } from '@/shared/lib/vocabulary'
import { meReply, mockApi, renderApp } from '@/test/utils'

/** `/auth/me` de un negocio de canchas. */
function courtsMe(role: 'owner' | 'employee' = 'owner') {
  const me = meReply(role)
  const body = me.body as { tenant: Record<string, unknown> }
  body.tenant.business_type = 'sports_court'
  body.tenant.name = 'Canchas El Golazo'
  return me
}

const branch = {
  id: 'b1',
  name: 'Canchas El Golazo',
  address: null,
  phone: null,
  timezone: 'America/Lima',
  created_at: '2026-12-21T00:00:00Z',
  updated_at: '2026-12-21T00:00:00Z',
}
const futbol5 = {
  id: 's1',
  name: 'Fútbol 5',
  description: null,
  price_cents: 8000,
  duration_minutes: 60,
  buffer_minutes: 0,
  is_active: true,
  employee_ids: ['c1', 'c2'],
  created_at: '2026-12-21T00:00:00Z',
  updated_at: '2026-12-21T00:00:00Z',
}
const court = (id: string, name: string) => ({
  id,
  branch_id: 'b1',
  user_id: null,
  display_name: name,
  email: null,
  phone: null,
  is_active: true,
  service_ids: ['s1'],
  created_at: '2026-12-21T00:00:00Z',
  updated_at: '2026-12-21T00:00:00Z',
})

const panel = (role: 'owner' | 'employee' = 'owner') => ({
  'GET /api/v1/auth/me': courtsMe(role),
  'GET /api/v1/auth/tenants': { status: 200, body: [] },
  'GET /api/v1/branches': { status: 200, body: [branch] },
  'GET /api/v1/services': { status: 200, body: [futbol5] },
  'GET /api/v1/employees': { status: 200, body: [court('c1', 'Cancha 1'), court('c2', 'Cancha 2')] },
  'GET /api/v1/bookings': { status: 200, body: [] },
})

afterEach(() => vi.restoreAllMocks())

describe('vocabulario por tipo de negocio', () => {
  it('canchas y modalidades en lugar de empleados y servicios', () => {
    const courts = vocabularyFor('sports_court')
    expect([courts.Resources, courts.Services, courts.who, courts.employeeRole]).toEqual([
      'Canchas',
      'Modalidades',
      '¿Qué cancha?',
      'Recepción',
    ])
    expect(courts.countResources(2)).toBe('2 canchas')
    expect(vocabularyFor('barbershop').Resources).toBe('Empleados')
    expect(vocabularyFor(undefined).who).toBe('¿Con quién?')
  })
})

describe('panel de un negocio de canchas', () => {
  it('habla de canchas y modalidades, y una cancha no pide email ni teléfono', async () => {
    mockApi(panel())
    renderApp('/app/employees')
    expect(await screen.findByRole('heading', { name: 'Canchas' })).toBeInTheDocument()
    const nav = screen.getAllByRole('navigation', { name: 'Principal' })[0] as HTMLElement
    expect(within(nav).getByRole('link', { name: /Modalidades/ })).toBeInTheDocument()
    expect(within(nav).queryByRole('link', { name: /Empleados/ })).not.toBeInTheDocument()

    await userEvent.click(screen.getByRole('button', { name: /Nueva cancha/ }))
    const dialog = await screen.findByRole('dialog')
    expect(within(dialog).getByText('Modalidades que admite')).toBeInTheDocument()
    expect(within(dialog).queryByLabelText(/Email/)).not.toBeInTheDocument()
  })

  it('recepción ve la agenda sin el aviso de cuenta no vinculada', async () => {
    mockApi(panel('employee'))
    renderApp('/app/agenda')
    expect(await screen.findByRole('heading', { name: /Agenda/ })).toBeInTheDocument()
    expect(screen.queryByText(/no está vinculada/)).not.toBeInTheDocument()
    expect(screen.getByText('Recepción')).toBeInTheDocument()
  })
})

describe('página pública de canchas', () => {
  it('pregunta qué reservar y en qué cancha, y recuerda que se paga en el local', async () => {
    mockApi({
      'GET /api/v1/public/golazo': {
        status: 200,
        body: {
          business: {
            name: 'Canchas El Golazo',
            slug: 'golazo',
            business_type: 'sports_court',
            timezone: 'America/Lima',
            currency: 'PEN',
            max_advance_days: 30,
            address: null,
            phone: null,
          },
          services: [{ ...futbol5, employee_ids: ['c1', 'c2'] }],
          employees: [
            { id: 'c1', display_name: 'Cancha 1' },
            { id: 'c2', display_name: 'Cancha 2' },
          ],
          opening_hours: [],
        },
      },
    })
    renderApp('/b/golazo')
    expect(await screen.findByRole('heading', { name: '¿Qué quieres reservar?' })).toBeInTheDocument()
    expect(screen.getByText(/Canchas deportivas/)).toBeInTheDocument()
    await userEvent.click(screen.getByRole('button', { name: /Fútbol 5/ }))
    expect(await screen.findByRole('heading', { name: '¿Qué cancha?' })).toBeInTheDocument()
    expect(screen.getByRole('button', { name: 'Cualquier cancha libre' })).toBeInTheDocument()
    expect(screen.getByRole('list', { name: 'Pasos' })).toHaveTextContent('Cancha')
  })
})

describe('tarifas por franja', () => {
  it('edita las franjas agrupando días y guarda una por día', async () => {
    const calls = mockApi({
      ...panel(),
      'GET /api/v1/tenant': {
        status: 200,
        body: {
          id: 't1',
          slug: 'golazo',
          name: 'Canchas El Golazo',
          business_type: 'sports_court',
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
      'GET /api/v1/services/s1/rates': {
        status: 200,
        body: {
          rates: [6, 7].map((weekday) => ({
            weekday,
            starts_at: '08:00',
            ends_at: '23:00',
            price_cents: 9000,
          })),
        },
      },
      'PUT /api/v1/services/s1/rates': (body) => ({ status: 200, body }),
    })
    renderApp('/app/services')
    await userEvent.click(await screen.findByRole('button', { name: 'Tarifas por franja de Fútbol 5' }))
    const dialog = await screen.findByRole('dialog')
    // Sábado y domingo con la misma franja: una sola fila.
    const days = within(dialog).getByRole('group', { name: 'Días de la franja 1' })
    expect(within(days).getByRole('button', { name: 'sábado' })).toHaveAttribute('aria-pressed', 'true')
    expect(within(days).getByRole('button', { name: 'lunes' })).toHaveAttribute('aria-pressed', 'false')

    // Nueva franja: L–V de 18:00 a 23:00; se cambia el precio.
    await userEvent.click(within(dialog).getByRole('button', { name: /Añadir franja/ }))
    const price = within(dialog).getAllByLabelText('Precio')[1] as HTMLInputElement
    await userEvent.clear(price)
    await userEvent.type(price, '95')
    await userEvent.click(within(dialog).getByRole('button', { name: 'Guardar tarifas' }))

    await waitFor(() => expect(calls.some((c) => c.method === 'PUT')).toBe(true))
    const put = calls.find((c) => c.method === 'PUT')
    const rates =
      (put?.body as { rates: { weekday: number; price_cents: number }[] } | undefined)?.rates ?? []
    expect(rates).toHaveLength(7)
    expect(rates.filter((r) => r.price_cents === 9500).map((r) => r.weekday)).toEqual([1, 2, 3, 4, 5])
  })

  it('la página pública muestra «desde» y el precio de cada hora', async () => {
    const tomorrow = new Date(Date.now() + 86_400_000).toISOString().slice(0, 10)
    mockApi({
      'GET /api/v1/public/golazo': {
        status: 200,
        body: {
          business: {
            name: 'Canchas El Golazo',
            slug: 'golazo',
            business_type: 'sports_court',
            timezone: 'America/Lima',
            currency: 'PEN',
            max_advance_days: 30,
            address: null,
            phone: null,
          },
          services: [{ ...futbol5, employee_ids: ['c1'], min_price_cents: 8000, max_price_cents: 9000 }],
          employees: [{ id: 'c1', display_name: 'Cancha 1' }],
          opening_hours: [],
        },
      },
      'GET /api/v1/public/golazo/availability': {
        status: 200,
        body: {
          date: tomorrow,
          timezone: 'America/Lima',
          slots: [
            {
              starts_at: '2030-01-01T22:00:00Z',
              ends_at: '2030-01-01T23:00:00Z',
              employee_ids: ['c1'],
              price_cents: 8000,
            },
            {
              starts_at: '2030-01-01T23:00:00Z',
              ends_at: '2030-01-02T00:00:00Z',
              employee_ids: ['c1'],
              price_cents: 9000,
            },
          ],
        },
      },
    })
    renderApp('/b/golazo')
    const card = await screen.findByRole('button', { name: /Fútbol 5/ })
    expect(card).toHaveTextContent(/desde\s*80,00/)
    await userEvent.click(card)
    await userEvent.click(await screen.findByRole('radio', { name: /^18:00, 90,00/ }))
    expect(screen.getByText(/Fútbol 5 · 90,00/)).toBeInTheDocument()
  })
})

describe('varias horas en una reserva online', () => {
  it('elige 17:00 y 18:00, suma el total y confirma con un enlace por hora', async () => {
    // Fecha lejana (hora de Lima = UTC-5): siempre en el futuro.
    const at = (h: number) => new Date(Date.UTC(2030, 0, 1, h + 5)).toISOString()
    const view = (id: string, h: number, price: number) => ({
      id,
      status: 'confirmed',
      service_id: 's1',
      employee_id: 'c1',
      starts_at: at(h),
      ends_at: at(h + 1),
      timezone: 'America/Lima',
      business_name: 'Canchas El Golazo',
      service_name: 'Fútbol 5',
      employee_name: 'Cancha 1',
      customer_name: 'Los Tigres',
      price_cents: price,
      currency: 'PEN',
      can_cancel: true,
      can_reschedule: true,
      changes_until: null,
      reschedules_left: 2,
    })
    const calls = mockApi({
      'GET /api/v1/public/golazo': {
        status: 200,
        body: {
          business: {
            name: 'Canchas El Golazo',
            slug: 'golazo',
            business_type: 'sports_court',
            timezone: 'America/Lima',
            currency: 'PEN',
            max_advance_days: 30,
            address: null,
            phone: null,
            max_public_slots: 2,
          },
          services: [{ ...futbol5, employee_ids: ['c1'], min_price_cents: 8000, max_price_cents: 9000 }],
          employees: [{ id: 'c1', display_name: 'Cancha 1' }],
          opening_hours: [],
        },
      },
      'GET /api/v1/public/golazo/availability': {
        status: 200,
        body: {
          date: '2030-01-01',
          timezone: 'America/Lima',
          slots: [
            [17, 8000],
            [18, 9000],
            [19, 9000],
          ].map(([h = 0, price]) => ({
            starts_at: at(h),
            ends_at: at(h + 1),
            employee_ids: ['c1'],
            price_cents: price,
          })),
        },
      },
      'POST /api/v1/public/golazo/bookings': {
        status: 201,
        body: {
          ...view('b1', 17, 8000),
          manage_token: 'tok-1',
          also: [{ ...view('b2', 18, 9000), manage_token: 'tok-2' }],
        },
      },
    })
    renderApp('/b/golazo')
    await userEvent.click(await screen.findByRole('button', { name: /Fútbol 5/ }))
    expect(await screen.findByText(/Puedes elegir hasta 2 horas/)).toBeInTheDocument()
    await userEvent.click(screen.getByRole('checkbox', { name: /^17:00/ }))
    await userEvent.click(screen.getByRole('checkbox', { name: /^18:00/ }))
    // Con el máximo elegido, la tercera no se puede marcar.
    expect(screen.getByRole('checkbox', { name: /^19:00/ })).toBeDisabled()
    expect(screen.getByText(/17:00 y 18:00 · 2 × 60 min/)).toBeInTheDocument()
    expect(screen.getByText(/Fútbol 5 · 170,00/)).toBeInTheDocument()

    await userEvent.click(screen.getByRole('button', { name: 'Continuar' }))
    await userEvent.type(await screen.findByLabelText('Nombre y apellidos'), 'Los Tigres')
    await userEvent.type(screen.getByLabelText('Teléfono'), '+51 999 111 222')
    await userEvent.click(screen.getByRole('button', { name: 'Confirmar reserva' }))

    expect(await screen.findByText('Total')).toBeInTheDocument()
    expect(screen.getByRole('link', { name: 'Gestionar la reserva de las 18:00' })).toHaveAttribute(
      'href',
      '/b/golazo/reserva/b2?token=tok-2',
    )
    const post = calls.find((c) => c.method === 'POST')?.body as Record<string, unknown> | undefined
    expect(post?.extra_starts_at).toEqual([expect.stringMatching(/T18:00$/)])
    expect(post?.starts_at).toMatch(/T17:00$/)
  })
})

describe('reservas fijas', () => {
  const seriesRow = {
    id: 'sr1',
    service_id: 's1',
    service_name: 'Fútbol 5',
    employee_id: 'c1',
    employee_name: 'Cancha 1',
    customer_id: 'cu1',
    customer_name: 'Los Tigres',
    first_date: '2027-01-05',
    start_time: '20:00',
    weeks: 8,
    notes: null,
    cancelled_at: null,
    upcoming: 6,
    next_starts_at: '2027-01-13T01:00:00Z',
    created_at: '2026-12-22T00:00:00Z',
  }

  it('lista las series y cancela una tras confirmar', async () => {
    const calls = mockApi({
      ...panel(),
      'GET /api/v1/booking-series': { status: 200, body: [seriesRow] },
      'POST /api/v1/booking-series/sr1/cancel': { status: 200, body: { cancelled: 6 } },
    })
    renderApp('/app/agenda/fijas')
    expect(await screen.findByText('Los Tigres')).toBeInTheDocument()
    expect(screen.getByText(/Cada martes a las 20:00 · Fútbol 5 en Cancha 1 · 8 semanas/)).toBeInTheDocument()
    expect(screen.getByText(/quedan 6/)).toBeInTheDocument()
    await userEvent.click(screen.getByRole('button', { name: 'Cancelar serie' }))
    const dialog = await screen.findByRole('alertdialog')
    expect(dialog).toHaveTextContent('Se anularán las 6 fechas')
    await userEvent.click(within(dialog).getByRole('button', { name: 'Cancelar serie' }))
    await waitFor(() => expect(calls.some((c) => c.path === '/api/v1/booking-series/sr1/cancel')).toBe(true))
  })

  it('comprueba las fechas, marca las ocupadas y crea las libres', async () => {
    const calls = mockApi({
      ...panel(),
      'GET /api/v1/booking-series': { status: 200, body: [] },
      'GET /api/v1/customers': { status: 200, body: [] },
      'POST /api/v1/booking-series/preview': {
        status: 200,
        body: {
          dates: [
            { date: '2027-01-05', available: true, reason: null },
            { date: '2027-01-12', available: false, reason: 'Ese horario ya no está disponible' },
            { date: '2027-01-19', available: true, reason: null },
          ],
        },
      },
      'POST /api/v1/booking-series': {
        status: 201,
        body: { id: 'sr1', created: ['2027-01-05', '2027-01-19'], skipped: [] },
      },
    })
    renderApp('/app/agenda/fijas')
    await userEvent.click(await screen.findByRole('button', { name: /Nueva reserva fija/ }))
    const dialog = await screen.findByRole('dialog')
    const create = within(dialog).getByRole('button', { name: /^Crear/ })
    expect(create).toBeDisabled()

    await userEvent.click(within(dialog).getByRole('button', { name: 'Comprobar fechas' }))
    expect(
      await within(dialog).findByText('2 de 3 fechas libres; las demás se saltarán.'),
    ).toBeInTheDocument()
    expect(within(dialog).getByText(/Ese horario ya no está disponible/)).toBeInTheDocument()

    await userEvent.type(within(dialog).getByLabelText('Nombre del cliente'), 'Los Tigres')
    await userEvent.click(within(dialog).getByRole('button', { name: 'Crear 2 reservas' }))
    await waitFor(() =>
      expect(calls.some((c) => c.method === 'POST' && c.path === '/api/v1/booking-series')).toBe(true),
    )
    const body = calls.find((c) => c.method === 'POST' && c.path === '/api/v1/booking-series')
      ?.body as Record<string, unknown>
    expect(body).toMatchObject({ service_id: 's1', employee_id: 'c1', start_time: '20:00', weeks: 8 })
    expect(body.customer).toMatchObject({ full_name: 'Los Tigres' })
  })
})

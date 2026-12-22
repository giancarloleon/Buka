import { screen, within } from '@testing-library/react'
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

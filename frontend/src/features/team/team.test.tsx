import { screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { meReply, mockApi, renderApp } from '@/test/utils'

const members = [
  {
    user_id: 'u1',
    full_name: 'Ana Pérez',
    email: 'ana@example.com',
    role: 'owner',
    employee_id: null,
    employee_name: null,
    joined_at: '2026-12-21T00:00:00Z',
  },
  {
    user_id: 'u2',
    full_name: 'Luis Gómez',
    email: 'luis@example.com',
    role: 'employee',
    employee_id: 'e1',
    employee_name: 'Luis',
    joined_at: '2026-12-21T00:00:00Z',
  },
]
const employees = [
  {
    id: 'e1',
    branch_id: 'b1',
    user_id: 'u2',
    display_name: 'Luis',
    email: null,
    phone: null,
    is_active: true,
    service_ids: [],
    created_at: '2026-12-21T00:00:00Z',
    updated_at: '2026-12-21T00:00:00Z',
  },
  {
    id: 'e2',
    branch_id: 'b1',
    user_id: null,
    display_name: 'Marta',
    email: null,
    phone: null,
    is_active: true,
    service_ids: [],
    created_at: '2026-12-21T00:00:00Z',
    updated_at: '2026-12-21T00:00:00Z',
  },
]

const ownerMe = () => {
  const me = meReply('owner')
  ;(me.body as { user: { id: string } }).user.id = 'u1'
  return me
}

const base = (me = ownerMe()) => ({
  'GET /api/v1/auth/me': me,
  'GET /api/v1/auth/tenants': {
    status: 200,
    body: [{ id: 't1', slug: 'barberia-centro', name: 'Barbería Centro', role: 'owner' }],
  },
  'GET /api/v1/team/members': { status: 200, body: members },
  'GET /api/v1/team/invitations': { status: 200, body: [] },
  'GET /api/v1/employees': { status: 200, body: employees },
})

afterEach(() => vi.restoreAllMocks())

describe('equipo', () => {
  it('lista los miembros y no ofrece retirar al propietario ni a uno mismo', async () => {
    mockApi(base())
    renderApp('/app/team')
    expect(await screen.findByText('Luis Gómez')).toBeInTheDocument()
    expect(screen.getByText('(tú)')).toBeInTheDocument()
    expect(screen.queryByRole('button', { name: 'Retirar a Ana Pérez' })).not.toBeInTheDocument()
    expect(screen.getByRole('button', { name: 'Retirar a Luis Gómez' })).toBeInTheDocument()
  })

  it('invita a un empleado vinculándolo a una ficha sin cuenta', async () => {
    const calls = mockApi({
      ...base(),
      'POST /api/v1/team/invitations': {
        status: 201,
        body: {
          id: 'i1',
          email: 'marta@example.com',
          role: 'employee',
          employee_id: 'e2',
          employee_name: 'Marta',
          expires_at: '2026-12-28T00:00:00Z',
          created_at: '2026-12-21T00:00:00Z',
        },
      },
    })
    renderApp('/app/team')
    const link = await screen.findByLabelText('Vincular a la ficha de empleado (opcional)')
    // Solo se ofrecen fichas sin cuenta.
    expect(within(link).queryByRole('option', { name: 'Luis' })).not.toBeInTheDocument()
    await userEvent.type(screen.getByLabelText('Email'), 'marta@example.com')
    await userEvent.selectOptions(link, 'e2')
    await userEvent.click(screen.getByRole('button', { name: 'Enviar invitación' }))

    await waitFor(() => expect(calls.some((c) => c.method === 'POST')).toBe(true))
    expect(calls.find((c) => c.method === 'POST')?.body).toEqual({
      email: 'marta@example.com',
      role: 'employee',
      employee_id: 'e2',
    })
  })

  it('un administrador no puede invitar administradores', async () => {
    const adminMe = meReply('admin')
    mockApi(base(adminMe))
    renderApp('/app/team')
    const role = await screen.findByLabelText('Rol')
    expect(within(role).queryByRole('option', { name: 'Administrador' })).not.toBeInTheDocument()
  })
})

describe('aceptar invitación', () => {
  it('crea la cuenta y entra al panel', async () => {
    const calls = mockApi({
      'GET /api/v1/auth/me': { status: 401, body: { error: { code: 'unauthorized', message: 'x' } } },
      'GET /api/v1/invitations/lookup': {
        status: 200,
        body: {
          business_name: 'Barbería Centro',
          email: 'marta@example.com',
          role: 'employee',
          account_exists: false,
        },
      },
      'POST /api/v1/invitations/accept': meReply('employee'),
    })
    const { router } = renderApp('/invitacion?token=tok-1')
    expect(await screen.findByRole('heading', { name: 'Únete a Barbería Centro' })).toBeInTheDocument()
    await userEvent.type(screen.getByLabelText('Nombre completo'), 'Marta Ruiz')
    await userEvent.type(screen.getByLabelText('Contraseña'), 'clave-de-marta')
    await userEvent.type(screen.getByLabelText('Repite la contraseña'), 'clave-de-marta')
    await userEvent.click(screen.getByRole('button', { name: 'Crear cuenta y unirme' }))

    await waitFor(() => expect(router.state.location.pathname).toBe('/app'))
    expect(calls.find((c) => c.method === 'POST')?.body).toEqual({
      token: 'tok-1',
      full_name: 'Marta Ruiz',
      password: 'clave-de-marta',
    })
  })

  it('con cuenta existente pide solo la contraseña', async () => {
    mockApi({
      'GET /api/v1/auth/me': { status: 401, body: { error: { code: 'unauthorized', message: 'x' } } },
      'GET /api/v1/invitations/lookup': {
        status: 200,
        body: {
          business_name: 'Barbería Centro',
          email: 'ana@example.com',
          role: 'admin',
          account_exists: true,
        },
      },
    })
    renderApp('/invitacion?token=tok-2')
    expect(await screen.findByText(/Ya tienes una cuenta/)).toBeInTheDocument()
    expect(screen.queryByLabelText('Nombre completo')).not.toBeInTheDocument()
    expect(screen.getByRole('button', { name: 'Entrar y unirme' })).toBeInTheDocument()
  })

  it('un enlace no válido lo dice claramente', async () => {
    mockApi({
      'GET /api/v1/invitations/lookup': {
        status: 400,
        body: { error: { code: 'bad_request', message: 'La invitación no es válida o ha caducado' } },
      },
    })
    renderApp('/invitacion?token=caducado')
    expect(await screen.findByRole('heading', { name: 'Invitación no válida' })).toBeInTheDocument()
  })
})

describe('cambiar de empresa', () => {
  it('quien pertenece a varias empresas puede cambiar la activa', async () => {
    const calls = mockApi({
      ...base(),
      'GET /api/v1/auth/tenants': {
        status: 200,
        body: [
          { id: 't1', slug: 'barberia-centro', name: 'Barbería Centro', role: 'owner' },
          { id: 't2', slug: 'salon-norte', name: 'Salón Norte', role: 'admin' },
        ],
      },
      'POST /api/v1/auth/switch-tenant': meReply('admin'),
      'GET /api/v1/branches': { status: 200, body: [] },
    })
    renderApp('/app/team')
    const switcher = await screen.findByLabelText('Empresa activa')
    await userEvent.selectOptions(switcher, 't2')
    await waitFor(() => expect(calls.some((c) => c.path === '/api/v1/auth/switch-tenant')).toBe(true))
    expect(calls.find((c) => c.path === '/api/v1/auth/switch-tenant')?.body).toEqual({ tenant_id: 't2' })
  })
})

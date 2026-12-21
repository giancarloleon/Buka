import { screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { todayIn } from '@/shared/lib/datetime'
import { mockApi, renderApp } from '@/test/utils'

const profile = {
  business: {
    name: 'Barbería Centro',
    slug: 'centro',
    business_type: 'barbershop',
    timezone: 'America/Lima',
    currency: 'PEN',
    max_advance_days: 60,
    address: 'Av. Larco 123',
    phone: '+51 1 234',
  },
  services: [
    {
      id: 's1',
      name: 'Corte clásico',
      description: 'Tijera y máquina',
      price_cents: 2500,
      duration_minutes: 30,
      employee_ids: ['e1'],
    },
  ],
  employees: [{ id: 'e1', display_name: 'Luis' }],
}
const today = todayIn('America/Lima')
const slot = (time: string) => {
  const [h = 0, m = 0] = time.split(':').map(Number)
  const [y = 0, mo = 1, d = 1] = today.split('-').map(Number)
  return new Date(Date.UTC(y, mo - 1, d, h + 5, m)).toISOString()
}
const view = {
  id: 'bk1',
  status: 'confirmed',
  service_id: 's1',
  employee_id: 'e1',
  // Fecha lejana: así la cita siempre está en el futuro y se puede cancelar.
  starts_at: '2099-01-04T14:00:00Z',
  ends_at: '2099-01-04T14:30:00Z',
  timezone: 'America/Lima',
  business_name: 'Barbería Centro',
  service_name: 'Corte clásico',
  employee_name: 'Luis',
  customer_name: 'Carlos Ruiz',
  price_cents: 2500,
  currency: 'PEN',
  can_cancel: true,
  can_reschedule: true,
  changes_until: '2099-01-04T14:00:00Z',
  reschedules_left: 2,
}

const base = {
  'GET /api/v1/public/centro': { status: 200, body: profile },
  'GET /api/v1/public/centro/availability': {
    status: 200,
    body: {
      date: today,
      timezone: 'America/Lima',
      slots: [{ starts_at: slot('23:00'), ends_at: slot('23:30'), employee_ids: ['e1'] }],
    },
  },
}

afterEach(() => vi.restoreAllMocks())

async function goToDetails() {
  await userEvent.click(await screen.findByRole('button', { name: /Corte clásico/ }))
  await userEvent.click(await screen.findByRole('button', { name: 'Cualquiera disponible' }))
  await userEvent.click(await screen.findByRole('radio', { name: '23:00' }))
  await userEvent.click(screen.getByRole('button', { name: 'Continuar' }))
}

describe('página pública de reservas', () => {
  it('muestra el negocio y sus servicios con precio', async () => {
    mockApi(base)
    renderApp('/b/centro')
    expect(await screen.findByRole('heading', { name: 'Barbería Centro' })).toBeInTheDocument()
    expect(screen.getByText('Av. Larco 123')).toBeInTheDocument()
    expect(screen.getByText('Tijera y máquina')).toBeInTheDocument()
    expect(screen.getByText(/25,00/)).toBeInTheDocument()
  })

  it('avisa si el negocio no existe o aún no está publicado', async () => {
    mockApi({})
    renderApp('/b/no-existe')
    expect(await screen.findByRole('heading', { name: 'Página no disponible' })).toBeInTheDocument()
    expect(screen.getByText(/todavía no está activa/)).toBeInTheDocument()
  })

  it('completa la reserva paso a paso y ofrece el enlace de gestión', async () => {
    const calls = mockApi({
      ...base,
      'POST /api/v1/public/centro/bookings': { status: 201, body: { ...view, manage_token: 'tok-secreto' } },
    })
    renderApp('/b/centro')
    await goToDetails()

    await userEvent.type(await screen.findByLabelText('Nombre y apellidos'), 'Carlos Ruiz')
    await userEvent.type(screen.getByLabelText('Teléfono'), '+51 999 111')
    await userEvent.click(screen.getByRole('button', { name: 'Confirmar reserva' }))

    expect(await screen.findByRole('heading', { name: '¡Reserva confirmada!' })).toBeInTheDocument()
    expect(screen.getByRole('link', { name: 'gestionar mi reserva' })).toHaveAttribute(
      'href',
      '/b/centro/reserva/bk1?token=tok-secreto',
    )
    const post = calls.find((c) => c.method === 'POST' && c.path === '/api/v1/public/centro/bookings')
    expect(post?.body).toEqual({
      service_id: 's1',
      starts_at: `${today}T23:00`,
      customer: { full_name: 'Carlos Ruiz', phone: '+51 999 111', email: '' },
    })
    expect(post?.headers['X-CSRF-Token']).toBe('test-csrf')
  })

  it('valida los datos del cliente antes de enviar', async () => {
    const calls = mockApi(base)
    renderApp('/b/centro')
    await goToDetails()
    await userEvent.click(await screen.findByRole('button', { name: 'Confirmar reserva' }))
    expect(await screen.findByText('Indica tu nombre')).toBeInTheDocument()
    expect(screen.getByText('Indica un teléfono válido')).toBeInTheDocument()
    expect(calls.some((c) => c.method === 'POST')).toBe(false)
  })

  it('si otra persona tomó la hora, vuelve a elegir', async () => {
    mockApi({
      ...base,
      'POST /api/v1/public/centro/bookings': {
        status: 409,
        body: { error: { code: 'conflict', message: 'Ese horario ya no está disponible' } },
      },
    })
    renderApp('/b/centro')
    await goToDetails()
    await userEvent.type(await screen.findByLabelText('Nombre y apellidos'), 'Carlos')
    await userEvent.type(screen.getByLabelText('Teléfono'), '+51 999 111')
    await userEvent.click(screen.getByRole('button', { name: 'Confirmar reserva' }))
    expect(await screen.findByRole('heading', { name: 'Elige día y hora' })).toBeInTheDocument()
  })
})

describe('gestionar mi reserva', () => {
  it('muestra la reserva y permite cancelarla', async () => {
    const calls = mockApi({
      'GET /api/v1/public/centro/bookings/bk1': { status: 200, body: view },
      'POST /api/v1/public/centro/bookings/bk1/cancel': {
        status: 200,
        body: { ...view, status: 'cancelled', can_cancel: false, can_reschedule: false },
      },
    })
    renderApp('/b/centro/reserva/bk1?token=tok-secreto')
    expect(await screen.findByText('Corte clásico')).toBeInTheDocument()

    await userEvent.click(screen.getByRole('button', { name: 'Cancelar reserva' }))
    const dialog = await screen.findByRole('alertdialog')
    await userEvent.click(within(dialog).getByRole('button', { name: 'Cancelar reserva' }))

    expect(await screen.findByText(/La reserva está cancelada/)).toBeInTheDocument()
    expect(calls.find((c) => c.method === 'POST')?.body).toEqual({ token: 'tok-secreto' })
    await waitFor(() =>
      expect(screen.queryByRole('button', { name: 'Cancelar reserva' })).not.toBeInTheDocument(),
    )
  })

  it('sin token o con token incorrecto no muestra nada', async () => {
    mockApi({})
    renderApp('/b/centro/reserva/bk1?token=malo')
    expect(await screen.findByRole('heading', { name: 'Reserva no encontrada' })).toBeInTheDocument()
  })

  it('permite cambiar la fecha y la hora', async () => {
    const calls = mockApi({
      ...base,
      'GET /api/v1/public/centro/bookings/bk1': { status: 200, body: view },
      'POST /api/v1/public/centro/bookings/bk1/reschedule': {
        status: 200,
        body: { ...view, starts_at: slot('23:00'), ends_at: slot('23:30'), reschedules_left: 1 },
      },
    })
    renderApp('/b/centro/reserva/bk1?token=tok-secreto')

    await userEvent.click(await screen.findByRole('button', { name: 'Cambiar fecha u hora' }))
    expect(screen.getByRole('heading', { name: 'Elige la nueva fecha y hora' })).toBeInTheDocument()
    const confirm = screen.getByRole('button', { name: 'Confirmar cambio' })
    expect(confirm).toBeDisabled()
    await userEvent.click(await screen.findByRole('radio', { name: '23:00' }))
    await userEvent.click(confirm)

    expect(await screen.findByText(/Listo: tu nueva cita es el/)).toBeInTheDocument()
    const post = calls.find((c) => c.method === 'POST')
    expect(post?.path).toBe('/api/v1/public/centro/bookings/bk1/reschedule')
    expect(post?.body).toEqual({ token: 'tok-secreto', starts_at: `${today}T23:00`, employee_id: 'e1' })
    expect(post?.headers['X-CSRF-Token']).toBe('test-csrf')
  })

  it('si el negocio debe aprobar el cambio, lo indica', async () => {
    mockApi({
      ...base,
      'GET /api/v1/public/centro/bookings/bk1': { status: 200, body: view },
      'POST /api/v1/public/centro/bookings/bk1/reschedule': {
        status: 200,
        body: { ...view, status: 'pending', reschedules_left: 1 },
      },
    })
    renderApp('/b/centro/reserva/bk1?token=tok-secreto')
    await userEvent.click(await screen.findByRole('button', { name: 'Cambiar fecha u hora' }))
    await userEvent.click(await screen.findByRole('radio', { name: '23:00' }))
    await userEvent.click(screen.getByRole('button', { name: 'Confirmar cambio' }))
    expect(await screen.findByText(/El negocio tiene que confirmarlo/)).toBeInTheDocument()
  })

  it('si la hora se acaba de ocupar, pide elegir otra', async () => {
    mockApi({
      ...base,
      'GET /api/v1/public/centro/bookings/bk1': { status: 200, body: view },
      'POST /api/v1/public/centro/bookings/bk1/reschedule': {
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
    renderApp('/b/centro/reserva/bk1?token=tok-secreto')
    await userEvent.click(await screen.findByRole('button', { name: 'Cambiar fecha u hora' }))
    await userEvent.click(await screen.findByRole('radio', { name: '23:00' }))
    await userEvent.click(screen.getByRole('button', { name: 'Confirmar cambio' }))
    expect(await screen.findByText('Ese horario ya no está disponible')).toBeInTheDocument()
    expect(screen.getByRole('button', { name: 'Confirmar cambio' })).toBeDisabled()
  })

  it('fuera de plazo no ofrece cambios y remite al negocio', async () => {
    mockApi({
      ...base,
      'GET /api/v1/public/centro/bookings/bk1': {
        status: 200,
        body: { ...view, can_cancel: false, can_reschedule: false },
      },
    })
    renderApp('/b/centro/reserva/bk1?token=tok-secreto')
    expect(await screen.findByText(/Llama al negocio: \+51 1 234/)).toBeInTheDocument()
    expect(screen.queryByRole('button', { name: 'Cancelar reserva' })).not.toBeInTheDocument()
    expect(screen.queryByRole('button', { name: 'Cambiar fecha u hora' })).not.toBeInTheDocument()
  })
})

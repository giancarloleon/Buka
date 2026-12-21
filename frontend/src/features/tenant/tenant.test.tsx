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

afterEach(() => vi.restoreAllMocks())

describe('configuración del negocio', () => {
  it('el propietario puede editar y guardar', async () => {
    const calls = mockApi({
      'GET /api/v1/auth/me': meReply('owner'),
      'GET /api/v1/tenant': { status: 200, body: tenant },
      'PATCH /api/v1/tenant': (body) => ({ status: 200, body: { ...tenant, ...(body as object) } }),
    })
    renderApp('/app/settings')

    const name = await screen.findByLabelText('Nombre del negocio')
    await screen.findByDisplayValue('Barbería Centro')
    await userEvent.clear(name)
    await userEvent.type(name, 'Barbería Norte')
    await userEvent.click(screen.getByRole('button', { name: 'Guardar cambios' }))

    expect(await screen.findByText('Cambios guardados.')).toBeInTheDocument()
    expect(calls.find((c) => c.method === 'PATCH')?.body).toMatchObject({ name: 'Barbería Norte' })
  })

  it('un empleado ve los datos pero no puede editarlos', async () => {
    mockApi({
      'GET /api/v1/auth/me': meReply('employee'),
      'GET /api/v1/tenant': { status: 200, body: tenant },
    })
    renderApp('/app/settings')

    expect(await screen.findByDisplayValue('Barbería Centro')).toBeDisabled()
    expect(screen.getByText(/Solo el propietario o un administrador/)).toBeInTheDocument()
    expect(screen.queryByRole('button', { name: 'Guardar cambios' })).not.toBeInTheDocument()
  })

  it('el propietario configura recordatorios y avisos al equipo', async () => {
    const calls = mockApi({
      'GET /api/v1/auth/me': meReply('owner'),
      'GET /api/v1/tenant': { status: 200, body: tenant },
      'PATCH /api/v1/tenant': (body) => ({ status: 200, body: { ...tenant, ...(body as object) } }),
    })
    renderApp('/app/settings')

    const card = within(await screen.findByRole('form', { name: 'Notificaciones' }))
    const when = card.getByLabelText('Enviar el recordatorio')
    expect(when).toHaveValue('24')
    await userEvent.selectOptions(when, '2')
    await userEvent.click(card.getByRole('switch', { name: 'Avisar al equipo de las reservas online' }))
    const save = card.getByRole('button', { name: 'Guardar' })
    await userEvent.click(save)

    // Guardado: el formulario vuelve a estar "limpio".
    await waitFor(() => expect(save).toBeDisabled())
    expect(calls.find((c) => c.method === 'PATCH')?.body).toEqual({
      reminders_enabled: true,
      reminder_hours_before: 2,
      notify_team: false,
    })
  })

  it('sin recordatorio no se elige la antelación', async () => {
    mockApi({
      'GET /api/v1/auth/me': meReply('owner'),
      'GET /api/v1/tenant': { status: 200, body: tenant },
    })
    renderApp('/app/settings')

    const toggle = await screen.findByRole('switch', { name: 'Recordatorio al cliente antes de la cita' })
    await userEvent.click(toggle)
    expect(screen.getByLabelText('Enviar el recordatorio')).toBeDisabled()
  })

  it('un empleado no puede cambiar las notificaciones', async () => {
    mockApi({
      'GET /api/v1/auth/me': meReply('employee'),
      'GET /api/v1/tenant': { status: 200, body: tenant },
    })
    renderApp('/app/settings')

    expect(
      await screen.findByRole('switch', { name: 'Avisar al equipo de las reservas online' }),
    ).toBeDisabled()
    expect(screen.getByLabelText('Enviar el recordatorio')).toBeDisabled()
  })

  it('el propietario fija el plazo y los cambios de hora del cliente', async () => {
    const calls = mockApi({
      'GET /api/v1/auth/me': meReply('owner'),
      'GET /api/v1/tenant': { status: 200, body: tenant },
      'PATCH /api/v1/tenant': (body) => ({ status: 200, body: { ...tenant, ...(body as object) } }),
    })
    renderApp('/app/settings')

    const deadline = await screen.findByLabelText('Cancelar o cambiar online')
    expect(deadline).toHaveValue('0')
    await userEvent.selectOptions(deadline, '24')
    await userEvent.selectOptions(screen.getByLabelText('Cambios de hora por reserva'), '0')
    await userEvent.click(screen.getAllByRole('button', { name: 'Guardar' })[0]!)

    await waitFor(() =>
      expect(calls.find((c) => c.method === 'PATCH')?.body).toMatchObject({
        customer_change_min_hours: 24,
        customer_max_reschedules: 0,
      }),
    )
  })
})

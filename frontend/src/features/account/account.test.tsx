import { screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { meReply, mockApi, renderApp } from '@/test/utils'

const sessions = [
  {
    id: 's1',
    device: 'Chrome en Windows',
    created_at: '2026-12-20T10:00:00Z',
    last_seen_at: '2026-12-21T10:00:00Z',
    current: true,
  },
  {
    id: 's2',
    device: 'Safari en iPhone',
    created_at: '2026-12-18T10:00:00Z',
    last_seen_at: '2026-12-19T10:00:00Z',
    current: false,
  },
]

function unverifiedMe() {
  const reply = meReply('owner')
  const body = reply.body as { user: Record<string, unknown> }
  return { ...reply, body: { ...body, user: { ...body.user, email_verified: false } } }
}

afterEach(() => vi.restoreAllMocks())

describe('mi cuenta', () => {
  it('lista las sesiones y cierra otra o todas las demás', async () => {
    const calls = mockApi({
      'GET /api/v1/auth/me': meReply('employee'),
      'GET /api/v1/auth/sessions': { status: 200, body: sessions },
      'DELETE /api/v1/auth/sessions/s2': { status: 204 },
      'POST /api/v1/auth/sessions/revoke-others': { status: 204 },
    })
    renderApp('/app/account')

    const list = within(await screen.findByRole('list', { name: 'Sesiones abiertas' }))
    expect(await list.findByText('Chrome en Windows')).toBeInTheDocument()
    expect(list.getByText('Esta sesión')).toBeInTheDocument()
    // La actual no se cierra desde aquí.
    expect(
      list.queryByRole('button', { name: 'Cerrar la sesión de Chrome en Windows' }),
    ).not.toBeInTheDocument()

    await userEvent.click(list.getByRole('button', { name: 'Cerrar la sesión de Safari en iPhone' }))
    await waitFor(() => expect(calls.some((c) => c.method === 'DELETE' && c.path.endsWith('/s2'))).toBe(true))

    await userEvent.click(screen.getByRole('button', { name: 'Cerrar todas las demás' }))
    await waitFor(() =>
      expect(calls.some((c) => c.path === '/api/v1/auth/sessions/revoke-others')).toBe(true),
    )
  })

  it('cambia la contraseña y muestra el error si la actual es incorrecta', async () => {
    let attempt = 0
    const calls = mockApi({
      'GET /api/v1/auth/me': meReply('owner'),
      'GET /api/v1/auth/sessions': { status: 200, body: sessions },
      'POST /api/v1/auth/password/change': () =>
        attempt++ === 0
          ? {
              status: 422,
              body: {
                error: {
                  code: 'validation',
                  message: 'Datos no válidos',
                  fields: [{ field: 'current_password', message: 'La contraseña actual no es correcta' }],
                },
              },
            }
          : { status: 204 },
    })
    renderApp('/app/account')

    const form = within(await screen.findByRole('form', { name: 'Cambiar contraseña' }))
    await userEvent.type(form.getByLabelText('Contraseña actual'), 'mal')
    await userEvent.type(form.getByLabelText('Nueva contraseña'), 'nueva-clave-segura')
    await userEvent.type(form.getByLabelText('Repite la nueva contraseña'), 'nueva-clave-segura')
    await userEvent.click(form.getByRole('button', { name: 'Cambiar contraseña' }))
    expect(await form.findByText('La contraseña actual no es correcta')).toBeInTheDocument()

    await userEvent.clear(form.getByLabelText('Contraseña actual'))
    await userEvent.type(form.getByLabelText('Contraseña actual'), 'una-clave-segura')
    await userEvent.click(form.getByRole('button', { name: 'Cambiar contraseña' }))
    await waitFor(() => expect(form.getByLabelText('Contraseña actual')).toHaveValue(''))
    expect(calls.filter((c) => c.path === '/api/v1/auth/password/change').at(-1)?.body).toEqual({
      current_password: 'una-clave-segura',
      new_password: 'nueva-clave-segura',
    })
  })

  it('valida que las contraseñas nuevas coincidan sin llamar al servidor', async () => {
    const calls = mockApi({
      'GET /api/v1/auth/me': meReply('owner'),
      'GET /api/v1/auth/sessions': { status: 200, body: sessions },
    })
    renderApp('/app/account')
    const form = within(await screen.findByRole('form', { name: 'Cambiar contraseña' }))
    await userEvent.type(form.getByLabelText('Contraseña actual'), 'una-clave-segura')
    await userEvent.type(form.getByLabelText('Nueva contraseña'), 'nueva-clave-segura')
    await userEvent.type(form.getByLabelText('Repite la nueva contraseña'), 'otra-distinta')
    await userEvent.click(form.getByRole('button', { name: 'Cambiar contraseña' }))
    expect(await form.findByText('Las contraseñas no coinciden')).toBeInTheDocument()
    expect(calls.some((c) => c.path === '/api/v1/auth/password/change')).toBe(false)
  })
})

describe('verificación de email', () => {
  it('el panel avisa mientras no está verificado y permite reenviar', async () => {
    const calls = mockApi({
      'GET /api/v1/auth/me': unverifiedMe(),
      'GET /api/v1/auth/sessions': { status: 200, body: sessions },
      'POST /api/v1/auth/email/resend': { status: 202, body: { message: 'ok' } },
    })
    renderApp('/app/account')
    expect(await screen.findByText('Confirma tu email.')).toBeInTheDocument()
    expect(screen.getByText('Pendiente de confirmar')).toBeInTheDocument()
    await userEvent.click(screen.getByRole('button', { name: 'Reenviar enlace' }))
    expect(await screen.findByRole('button', { name: 'Enlace enviado' })).toBeDisabled()
    expect(calls.filter((c) => c.path === '/api/v1/auth/email/resend')).toHaveLength(1)
  })

  it('sin aviso cuando ya está verificado', async () => {
    mockApi({
      'GET /api/v1/auth/me': meReply('owner'),
      'GET /api/v1/auth/sessions': { status: 200, body: sessions },
    })
    renderApp('/app/account')
    expect(await screen.findByText('Confirmado')).toBeInTheDocument()
    expect(screen.queryByText('Confirma tu email.')).not.toBeInTheDocument()
  })

  it('abre el enlace del correo una sola vez', async () => {
    const calls = mockApi({ 'POST /api/v1/auth/email/verify': { status: 204 } })
    renderApp('/verificar-email?token=tok-123')
    expect(await screen.findByRole('heading', { name: 'Email confirmado' })).toBeInTheDocument()
    const posts = calls.filter((c) => c.path === '/api/v1/auth/email/verify')
    expect(posts).toHaveLength(1)
    expect(posts[0]?.body).toEqual({ token: 'tok-123' })
    expect(screen.getByRole('link', { name: 'Iniciar sesión' })).toBeInTheDocument()
  })

  it('explica un enlace usado o caducado', async () => {
    mockApi({
      'POST /api/v1/auth/email/verify': {
        status: 400,
        body: { error: { code: 'bad_request', message: 'El enlace no es válido o ha caducado' } },
      },
    })
    renderApp('/verificar-email?token=viejo')
    expect(await screen.findByRole('heading', { name: 'No se pudo confirmar' })).toBeInTheDocument()
  })
})

import { screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { meReply, mockApi, renderApp } from '@/test/utils'

afterEach(() => vi.restoreAllMocks())

const sessions = { status: 200, body: [] }
const recoveryCodes = Array.from({ length: 10 }, (_, i) => `abcd${i}-efgh${i}`)

function wrongField(field: string, message: string) {
  return {
    status: 422,
    body: { error: { code: 'validation_error', message: 'Datos no válidos', fields: [{ field, message }] } },
  }
}

describe('verificación en dos pasos en mi cuenta', () => {
  it('se activa con la contraseña, el QR y un primer código, y muestra los códigos de recuperación', async () => {
    let enabled = false
    const calls = mockApi({
      'GET /api/v1/auth/me': meReply('owner'),
      'GET /api/v1/auth/sessions': sessions,
      'GET /api/v1/auth/2fa': () => ({
        status: 200,
        body: { enabled, recovery_codes_remaining: enabled ? 10 : 0 },
      }),
      'POST /api/v1/auth/2fa/setup': {
        status: 200,
        body: {
          secret: 'JBSWY3DPEHPK3PXPJBSWY3DPEHPK3PXP',
          otpauth_uri: 'otpauth://totp/ReservaPro:ana%40example.com?secret=JBSWY3DPEHPK3PXPJBSWY3DPEHPK3PXP',
        },
      },
      'POST /api/v1/auth/2fa/enable': (body) => {
        if ((body as { code: string }).code !== '123456')
          return wrongField('code', 'El código no es correcto')
        enabled = true
        return { status: 200, body: { recovery_codes: recoveryCodes } }
      },
    })
    renderApp('/app/account')

    const start = within(await screen.findByRole('form', { name: 'Activar la verificación en dos pasos' }))
    await userEvent.type(start.getByLabelText('Contraseña'), 'una-clave-segura')
    await userEvent.click(start.getByRole('button', { name: 'Activar' }))

    expect(
      await screen.findByRole('img', { name: 'Código QR para la app de autenticación' }),
    ).toHaveAttribute('src', expect.stringMatching(/^data:image\/svg\+xml/))
    expect(screen.getByLabelText('Clave secreta')).toHaveTextContent('JBSW Y3DP EHPK 3PXP')
    const confirm = within(screen.getByRole('form', { name: 'Confirmar la verificación en dos pasos' }))
    await userEvent.type(confirm.getByLabelText('Código de la app'), '000000')
    await userEvent.click(confirm.getByRole('button', { name: 'Confirmar y activar' }))
    expect(await confirm.findByText('El código no es correcto')).toBeInTheDocument()

    await userEvent.clear(confirm.getByLabelText('Código de la app'))
    await userEvent.type(confirm.getByLabelText('Código de la app'), '123456')
    await userEvent.click(confirm.getByRole('button', { name: 'Confirmar y activar' }))

    const list = within(await screen.findByRole('list', { name: 'Códigos de recuperación' }))
    expect(list.getAllByRole('listitem')).toHaveLength(10)
    expect(list.getByText('abcd0-efgh0')).toBeInTheDocument()
    await userEvent.click(screen.getByRole('button', { name: 'Ya los he guardado' }))
    expect(await screen.findByText('Activada')).toBeInTheDocument()
    expect(screen.queryByRole('list', { name: 'Códigos de recuperación' })).not.toBeInTheDocument()
    expect(calls.find((c) => c.path === '/api/v1/auth/2fa/setup')?.body).toEqual({
      password: 'una-clave-segura',
    })
  })

  it('se desactiva con contraseña y código', async () => {
    let enabled = true
    const calls = mockApi({
      'GET /api/v1/auth/me': meReply('owner'),
      'GET /api/v1/auth/sessions': sessions,
      'GET /api/v1/auth/2fa': () => ({ status: 200, body: { enabled, recovery_codes_remaining: 2 } }),
      'POST /api/v1/auth/2fa/disable': () => {
        enabled = false
        return { status: 204 }
      },
    })
    renderApp('/app/account')

    expect(await screen.findByText(/Genera unos nuevos/)).toBeInTheDocument()
    await userEvent.click(screen.getByRole('button', { name: 'Desactivar' }))
    const form = within(screen.getByRole('form', { name: 'Desactivar la verificación en dos pasos' }))
    await userEvent.type(form.getByLabelText('Contraseña'), 'una-clave-segura')
    await userEvent.type(form.getByLabelText('Código'), '123456')
    await userEvent.click(form.getByRole('button', { name: 'Desactivar' }))

    expect(
      await screen.findByRole('form', { name: 'Activar la verificación en dos pasos' }),
    ).toBeInTheDocument()
    expect(calls.find((c) => c.path === '/api/v1/auth/2fa/disable')?.body).toEqual({
      password: 'una-clave-segura',
      code: '123456',
    })
  })

  it('genera códigos de recuperación nuevos', async () => {
    mockApi({
      'GET /api/v1/auth/me': meReply('owner'),
      'GET /api/v1/auth/sessions': sessions,
      'GET /api/v1/auth/2fa': { status: 200, body: { enabled: true, recovery_codes_remaining: 8 } },
      'POST /api/v1/auth/2fa/recovery-codes': { status: 200, body: { recovery_codes: recoveryCodes } },
    })
    renderApp('/app/account')

    await userEvent.click(await screen.findByRole('button', { name: 'Generar códigos nuevos' }))
    const form = within(screen.getByRole('form', { name: 'Generar códigos de recuperación nuevos' }))
    await userEvent.type(form.getByLabelText('Contraseña'), 'una-clave-segura')
    await userEvent.type(form.getByLabelText('Código'), '123456')
    await userEvent.click(form.getByRole('button', { name: 'Generar códigos' }))
    expect(await screen.findByRole('list', { name: 'Códigos de recuperación' })).toBeInTheDocument()
  })
})

describe('cambio de email', () => {
  it('pide el email nuevo y la contraseña, y muestra el cambio pendiente', async () => {
    let pending: string | null = null
    const calls = mockApi({
      'GET /api/v1/auth/me': () => {
        const reply = meReply('owner')
        const body = reply.body as { user: Record<string, unknown> }
        return { ...reply, body: { ...body, user: { ...body.user, pending_email: pending } } }
      },
      'GET /api/v1/auth/sessions': sessions,
      'GET /api/v1/auth/2fa': { status: 200, body: { enabled: false, recovery_codes_remaining: 0 } },
      'POST /api/v1/auth/email/change': (body) => {
        const { password, new_email } = body as { password: string; new_email: string }
        if (password !== 'una-clave-segura') return wrongField('password', 'La contraseña no es correcta')
        pending = new_email
        return { status: 202, body: { message: 'ok' } }
      },
    })
    renderApp('/app/account')

    await userEvent.click(await screen.findByRole('button', { name: 'Cambiar email' }))
    const form = within(screen.getByRole('form', { name: 'Cambiar email' }))
    await userEvent.type(form.getByLabelText('Email nuevo'), 'no-es-email')
    await userEvent.click(form.getByRole('button', { name: 'Enviar enlace' }))
    expect(await form.findByText('Email no válido')).toBeInTheDocument()
    expect(calls.some((c) => c.path === '/api/v1/auth/email/change')).toBe(false)

    await userEvent.clear(form.getByLabelText('Email nuevo'))
    await userEvent.type(form.getByLabelText('Email nuevo'), 'ana.nueva@example.com')
    await userEvent.type(form.getByLabelText('Contraseña'), 'mala')
    await userEvent.click(form.getByRole('button', { name: 'Enviar enlace' }))
    expect(await form.findByText('La contraseña no es correcta')).toBeInTheDocument()

    await userEvent.clear(form.getByLabelText('Contraseña'))
    await userEvent.type(form.getByLabelText('Contraseña'), 'una-clave-segura')
    await userEvent.click(form.getByRole('button', { name: 'Enviar enlace' }))
    expect(
      await screen.findByText(/Cambio pendiente: abre el enlace que enviamos a ana.nueva@example.com/),
    ).toBeInTheDocument()
    expect(screen.queryByRole('form', { name: 'Cambiar email' })).not.toBeInTheDocument()
  })

  it('abre el enlace del email nuevo una sola vez', async () => {
    const calls = mockApi({ 'POST /api/v1/auth/email/change/confirm': { status: 204 } })
    renderApp('/confirmar-email?token=tok-9')
    expect(await screen.findByRole('heading', { name: 'Email cambiado' })).toBeInTheDocument()
    const posts = calls.filter((c) => c.path === '/api/v1/auth/email/change/confirm')
    expect(posts).toHaveLength(1)
    expect(posts[0]?.body).toEqual({ token: 'tok-9' })
  })

  it('explica que el email ya lo usa otra cuenta', async () => {
    mockApi({
      'POST /api/v1/auth/email/change/confirm': {
        status: 409,
        body: { error: { code: 'conflict', message: 'Este email ya lo usa otra cuenta' } },
      },
    })
    renderApp('/confirmar-email?token=tok-9')
    expect(await screen.findByText(/Ese email ya lo usa otra cuenta/)).toBeInTheDocument()
    await waitFor(() =>
      expect(screen.getByRole('heading', { name: 'No se pudo cambiar el email' })).toBeInTheDocument(),
    )
  })
})

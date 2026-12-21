import { screen, waitFor } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { meReply, mockApi, renderApp, unauthorized } from '@/test/utils'

afterEach(() => vi.restoreAllMocks())

const twoFactorRequired = { status: 200, body: { two_factor_required: true } }

async function enterPassword() {
  await userEvent.type(await screen.findByLabelText('Email'), 'ana@example.com')
  await userEvent.type(screen.getByLabelText('Contraseña'), 'una-clave-segura')
  await userEvent.click(screen.getByRole('button', { name: 'Entrar' }))
}

describe('login con verificación en dos pasos', () => {
  it('pide el código tras la contraseña y entra con él', async () => {
    let attempt = 0
    const calls = mockApi({
      'GET /api/v1/auth/me': unauthorized,
      'POST /api/v1/auth/login': twoFactorRequired,
      'POST /api/v1/auth/login/2fa': () =>
        attempt++ === 0
          ? {
              status: 422,
              body: {
                error: {
                  code: 'validation_error',
                  message: 'Los datos enviados no son válidos',
                  fields: [{ field: 'code', message: 'El código no es correcto' }],
                },
              },
            }
          : meReply(),
    })
    const { router } = renderApp('/login')
    await enterPassword()

    expect(await screen.findByRole('heading', { name: 'Verificación en dos pasos' })).toBeInTheDocument()
    expect(router.state.location.pathname).toBe('/login')
    await userEvent.type(screen.getByLabelText('Código'), '000000')
    await userEvent.click(screen.getByRole('button', { name: 'Verificar' }))
    expect(await screen.findByText('El código no es correcto')).toBeInTheDocument()

    await userEvent.clear(screen.getByLabelText('Código'))
    await userEvent.type(screen.getByLabelText('Código'), '123456')
    await userEvent.click(screen.getByRole('button', { name: 'Verificar' }))
    await waitFor(() => expect(router.state.location.pathname).toBe('/app'))
    const second = calls.filter((c) => c.path === '/api/v1/auth/login/2fa').at(-1)
    expect(second?.body).toEqual({ code: '123456' })
    expect(second?.headers['X-CSRF-Token']).toBe('test-csrf')
  })

  it('permite usar un código de recuperación', async () => {
    const calls = mockApi({
      'GET /api/v1/auth/me': unauthorized,
      'POST /api/v1/auth/login': twoFactorRequired,
      'POST /api/v1/auth/login/2fa': meReply(),
    })
    renderApp('/login')
    await enterPassword()
    await userEvent.click(await screen.findByRole('button', { name: /Usa un código de recuperación/ }))
    await userEvent.type(screen.getByLabelText('Código de recuperación'), 'abcde-12345')
    await userEvent.click(screen.getByRole('button', { name: 'Verificar' }))
    await waitFor(() =>
      expect(calls.find((c) => c.path === '/api/v1/auth/login/2fa')?.body).toEqual({ code: 'abcde-12345' }),
    )
  })

  it('vuelve a pedir la contraseña si el login a medias caduca', async () => {
    mockApi({
      'GET /api/v1/auth/me': unauthorized,
      'POST /api/v1/auth/login': twoFactorRequired,
      'POST /api/v1/auth/login/2fa': {
        status: 400,
        body: {
          error: {
            code: 'bad_request',
            message: 'Demasiados códigos incorrectos; vuelve a introducir tu contraseña',
          },
        },
      },
    })
    renderApp('/login')
    await enterPassword()
    await userEvent.type(await screen.findByLabelText('Código'), '000000')
    await userEvent.click(screen.getByRole('button', { name: 'Verificar' }))

    expect(await screen.findByRole('heading', { name: 'Inicia sesión' })).toBeInTheDocument()
    expect(screen.getByRole('alert')).toHaveTextContent('Demasiados códigos incorrectos')
  })
})

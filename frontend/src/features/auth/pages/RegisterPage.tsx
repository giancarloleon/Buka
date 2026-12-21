import { zodResolver } from '@hookform/resolvers/zod'
import { type ChangeEvent, useMemo, useState } from 'react'
import { useForm, useWatch } from 'react-hook-form'
import { Link, useNavigate } from 'react-router'
import { FormField } from '@/components/form-field'
import { NativeSelect } from '@/components/native-select'
import { Button } from '@/components/ui/button'
import { Input } from '@/components/ui/input'
import { applyServerErrors } from '@/shared/forms/server-errors'
import { currencies, detectTimezone, timezones } from '@/shared/lib/locale'
import { useRegister } from '../api'
import { AuthLayout } from '../components/AuthLayout'
import { FormAlert } from '../components/FormAlert'
import { type RegisterValues, businessTypes, registerSchema, slugify } from '../schemas'
import { usePageTitle } from '@/shared/lib/use-page-title'

const FIELDS = [
  'full_name',
  'email',
  'password',
  'business_name',
  'business_slug',
  'business_type',
  'timezone',
  'currency',
] as const

export function RegisterPage() {
  usePageTitle('Registra tu negocio')
  const navigate = useNavigate()
  const registerBusiness = useRegister()
  const [formError, setFormError] = useState<string | null>(null)
  // Mientras el usuario no edite la dirección, se genera a partir del nombre.
  const [slugEdited, setSlugEdited] = useState(false)
  const timezoneOptions = useMemo(() => timezones(), [])

  const {
    register,
    handleSubmit,
    setError,
    setValue,
    control,
    formState: { errors, isSubmitting },
  } = useForm<RegisterValues>({
    resolver: zodResolver(registerSchema),
    defaultValues: {
      business_type: 'barbershop',
      timezone: detectTimezone(),
      currency: 'USD',
    },
  })

  const slug = useWatch({ control, name: 'business_slug' })

  const onSubmit = handleSubmit(async (values) => {
    setFormError(null)
    try {
      await registerBusiness.mutateAsync(values)
      navigate('/app', { replace: true })
    } catch (error) {
      setFormError(applyServerErrors(error, setError, FIELDS))
    }
  })

  const businessName = register('business_name', {
    onChange: (e: ChangeEvent<HTMLInputElement>) => {
      if (!slugEdited) setValue('business_slug', slugify(e.target.value), { shouldValidate: false })
    },
  })

  return (
    <AuthLayout
      title="Registra tu negocio"
      description="Crea tu cuenta y empieza a recibir reservas online."
      footer={
        <>
          ¿Ya tienes cuenta?{' '}
          <Link to="/login" className="font-medium text-primary hover:underline">
            Inicia sesión
          </Link>
        </>
      }
    >
      <form onSubmit={onSubmit} noValidate className="grid gap-6">
        <FormAlert message={formError} />

        <fieldset className="grid gap-4">
          <legend className="mb-1 text-sm font-semibold">Tus datos</legend>
          <FormField label="Nombre completo" error={errors.full_name?.message}>
            <Input autoComplete="name" {...register('full_name')} />
          </FormField>
          <FormField label="Email" error={errors.email?.message}>
            <Input type="email" autoComplete="email" {...register('email')} />
          </FormField>
          <FormField label="Contraseña" error={errors.password?.message} hint="Mínimo 8 caracteres.">
            <Input type="password" autoComplete="new-password" {...register('password')} />
          </FormField>
        </fieldset>

        <fieldset className="grid gap-4">
          <legend className="mb-1 text-sm font-semibold">Tu negocio</legend>
          <FormField label="Nombre del negocio" error={errors.business_name?.message}>
            <Input autoComplete="organization" {...businessName} />
          </FormField>
          <FormField
            label="Dirección de tu página de reservas"
            error={errors.business_slug?.message}
            hint={`Tus clientes reservarán en /b/${slug || 'tu-negocio'}`}
          >
            <Input
              autoCapitalize="none"
              spellCheck={false}
              {...register('business_slug', { onChange: () => setSlugEdited(true) })}
            />
          </FormField>
          <FormField label="Tipo de negocio" error={errors.business_type?.message}>
            <NativeSelect {...register('business_type')}>
              {businessTypes.map((t) => (
                <option key={t.value} value={t.value}>
                  {t.label}
                </option>
              ))}
            </NativeSelect>
          </FormField>
          <div className="grid gap-4 sm:grid-cols-2">
            <FormField label="Zona horaria" error={errors.timezone?.message}>
              <NativeSelect {...register('timezone')}>
                {timezoneOptions.map((tz) => (
                  <option key={tz} value={tz}>
                    {tz.replaceAll('_', ' ')}
                  </option>
                ))}
              </NativeSelect>
            </FormField>
            <FormField label="Moneda" error={errors.currency?.message}>
              <NativeSelect {...register('currency')}>
                {currencies.map((c) => (
                  <option key={c.code} value={c.code}>
                    {c.code} · {c.label}
                  </option>
                ))}
              </NativeSelect>
            </FormField>
          </div>
        </fieldset>

        <Button type="submit" disabled={isSubmitting} className="w-full">
          {isSubmitting ? 'Creando tu cuenta…' : 'Crear cuenta'}
        </Button>
      </form>
    </AuthLayout>
  )
}

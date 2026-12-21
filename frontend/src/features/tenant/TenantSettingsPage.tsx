import { zodResolver } from '@hookform/resolvers/zod'
import { useEffect, useMemo, useState } from 'react'
import { useForm } from 'react-hook-form'
import { z } from 'zod'
import { FormField } from '@/components/form-field'
import { NativeSelect } from '@/components/native-select'
import { Button } from '@/components/ui/button'
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card'
import { Input } from '@/components/ui/input'
import { useCanManage } from '@/features/auth/api'
import { useMainBranch } from '@/features/branches/api'
import { BranchCard } from '@/features/branches/BranchCard'
import { BusinessHoursCard } from '@/features/branches/BusinessHoursCard'
import { TimeBlocksCard } from '@/features/availability/TimeBlocksCard'
import { BookingSettingsCard } from './BookingSettingsCard'
import { NotificationSettingsCard } from './NotificationSettingsCard'
import { FormAlert } from '@/features/auth/components/FormAlert'
import { businessTypes } from '@/features/auth/schemas'
import { applyServerErrors } from '@/shared/forms/server-errors'
import { currencies, timezones } from '@/shared/lib/locale'
import { useTenant, useUpdateTenant } from './api'
import { usePageTitle } from '@/shared/lib/use-page-title'

const settingsSchema = z.object({
  name: z.string().trim().min(1, 'Campo obligatorio').max(120, 'Máximo 120 caracteres'),
  timezone: z.string().min(1),
  currency: z.string().regex(/^[A-Z]{3}$/),
})
type SettingsValues = z.infer<typeof settingsSchema>

export function TenantSettingsPage() {
  usePageTitle('Configuración')
  const { data: branch } = useMainBranch()
  const { data: tenant, isPending, isError } = useTenant()
  const update = useUpdateTenant()
  const [notice, setNotice] = useState<{ tone: 'error' | 'success'; text: string } | null>(null)
  const timezoneOptions = useMemo(() => timezones(), [])

  // El backend también lo impide; aquí solo evitamos ofrecer lo que fallaría.
  const canEdit = useCanManage()

  const {
    register,
    handleSubmit,
    reset,
    setError,
    formState: { errors, isSubmitting, isDirty },
  } = useForm<SettingsValues>({ resolver: zodResolver(settingsSchema) })

  useEffect(() => {
    if (tenant) reset({ name: tenant.name, timezone: tenant.timezone, currency: tenant.currency })
  }, [tenant, reset])

  const onSubmit = handleSubmit(async (values) => {
    setNotice(null)
    try {
      await update.mutateAsync(values)
      setNotice({ tone: 'success', text: 'Cambios guardados.' })
    } catch (error) {
      const message = applyServerErrors(error, setError, ['name', 'timezone', 'currency'])
      if (message) setNotice({ tone: 'error', text: message })
    }
  })

  if (isPending) return <p className="text-sm text-muted-foreground">Cargando…</p>
  if (isError || !tenant) {
    return <FormAlert message="No se pudo cargar la configuración del negocio." />
  }

  const typeLabel = businessTypes.find((t) => t.value === tenant.business_type)?.label

  return (
    <div className="mx-auto grid max-w-2xl gap-6">
      <div>
        <h1 className="text-2xl font-semibold tracking-tight">Configuración del negocio</h1>
        <p className="text-sm text-muted-foreground">
          {typeLabel} · página pública:{' '}
          <a
            href={`/b/${tenant.slug}`}
            target="_blank"
            rel="noreferrer"
            className="font-mono text-primary underline-offset-4 hover:underline"
          >
            /b/{tenant.slug}
          </a>
        </p>
      </div>

      <Card>
        <CardHeader>
          <CardTitle>Perfil</CardTitle>
          {!canEdit && (
            <CardDescription>
              Solo el propietario o un administrador pueden modificar estos datos.
            </CardDescription>
          )}
        </CardHeader>
        <CardContent>
          <form onSubmit={onSubmit} noValidate className="grid gap-4">
            {notice && <FormAlert tone={notice.tone} message={notice.text} />}
            <fieldset disabled={!canEdit} className="grid gap-4">
              <FormField label="Nombre del negocio" error={errors.name?.message}>
                <Input {...register('name')} />
              </FormField>
              <div className="grid gap-4 sm:grid-cols-2">
                <FormField label="Zona horaria" error={errors.timezone?.message}>
                  <NativeSelect {...register('timezone')}>
                    {!timezoneOptions.includes(tenant.timezone) && (
                      <option value={tenant.timezone}>{tenant.timezone}</option>
                    )}
                    {timezoneOptions.map((tz) => (
                      <option key={tz} value={tz}>
                        {tz.replaceAll('_', ' ')}
                      </option>
                    ))}
                  </NativeSelect>
                </FormField>
                <FormField label="Moneda" error={errors.currency?.message}>
                  <NativeSelect {...register('currency')}>
                    {!currencies.some((c) => c.code === tenant.currency) && (
                      <option value={tenant.currency}>{tenant.currency}</option>
                    )}
                    {currencies.map((c) => (
                      <option key={c.code} value={c.code}>
                        {c.code} · {c.label}
                      </option>
                    ))}
                  </NativeSelect>
                </FormField>
              </div>
            </fieldset>
            {canEdit && (
              <div className="flex justify-end">
                <Button type="submit" disabled={!isDirty || isSubmitting}>
                  {isSubmitting ? 'Guardando…' : 'Guardar cambios'}
                </Button>
              </div>
            )}
          </form>
        </CardContent>
      </Card>

      {branch && <BranchCard branch={branch} canEdit={canEdit} />}
      {branch && <BusinessHoursCard branchId={branch.id} canEdit={canEdit} />}
      <BookingSettingsCard key={tenant.updated_at} tenant={tenant} canEdit={canEdit} />
      <NotificationSettingsCard key={`n-${tenant.updated_at}`} tenant={tenant} canEdit={canEdit} />
      {branch && (
        <TimeBlocksCard
          scope={{ branchId: branch.id }}
          timezone={branch.timezone}
          canEdit={canEdit}
          title="Días cerrados"
          description="Festivos o cierres puntuales de todo el local: nadie podrá reservar esos días u horas."
        />
      )}
    </div>
  )
}

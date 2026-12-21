import { zodResolver } from '@hookform/resolvers/zod'
import { CalendarOff, Trash2 } from 'lucide-react'
import { useState } from 'react'
import { Controller, useForm, useWatch } from 'react-hook-form'
import { toast } from 'sonner'
import { ConfirmDialog } from '@/components/confirm-dialog'
import { FormField } from '@/components/form-field'
import { Badge } from '@/components/ui/badge'
import { Button } from '@/components/ui/button'
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card'
import { Checkbox } from '@/components/ui/checkbox'
import { Input } from '@/components/ui/input'
import { Label } from '@/components/ui/label'
import { ApiError } from '@/shared/api/client'
import { applyServerErrors } from '@/shared/forms/server-errors'
import { formatDateTime, todayIn } from '@/shared/lib/datetime'
import { type BlockScope, type TimeBlock, useCreateTimeBlock, useDeleteTimeBlock, useTimeBlocks } from './api'
import { type BlockFormValues as Values, blockFormSchema as schema, toLocalRange } from './blocks'

type Props = {
  scope: BlockScope
  timezone: string
  canEdit: boolean
  title: string
  description: string
}

/** Bloqueos puntuales de un empleado (vacaciones, médico) o de todo el local (festivos). */
export function TimeBlocksCard({ scope, timezone, canEdit, title, description }: Props) {
  const { data: blocks = [], isPending } = useTimeBlocks(scope)
  const create = useCreateTimeBlock(scope)
  const remove = useDeleteTimeBlock()
  const [toDelete, setToDelete] = useState<TimeBlock | null>(null)
  const today = todayIn(timezone)
  const idPrefix = 'employeeId' in scope ? `emp-${scope.employeeId}` : `branch-${scope.branchId}`

  const {
    register,
    handleSubmit,
    setError,
    reset,
    control,
    formState: { errors, isSubmitting },
  } = useForm<Values>({
    resolver: zodResolver(schema),
    defaultValues: {
      from_date: today,
      to_date: today,
      all_day: true,
      from_time: '',
      to_time: '',
      reason: '',
    },
  })
  const allDay = useWatch({ control, name: 'all_day' })

  const onSubmit = handleSubmit(async (values) => {
    try {
      await create.mutateAsync({ ...toLocalRange(values), reason: values.reason })
      toast.success('Bloqueo añadido')
      reset({ ...values, reason: '' })
    } catch (error) {
      // starts_at / ends_at del servidor → campos del formulario.
      if (error instanceof ApiError) {
        for (const f of error.fields) {
          if (f.field === 'starts_at') setError('from_date', { message: f.message })
          if (f.field === 'ends_at') setError('to_date', { message: f.message })
        }
      }
      const message = applyServerErrors(error, setError, ['reason'])
      if (message && !(error instanceof ApiError && error.fields.length > 0)) toast.error(message)
    }
  })

  const confirmDelete = async () => {
    if (!toDelete) return
    try {
      await remove.mutateAsync(toDelete.id)
      toast.success('Bloqueo eliminado')
    } catch {
      toast.error('No se pudo eliminar el bloqueo')
    } finally {
      setToDelete(null)
    }
  }

  return (
    <Card>
      <CardHeader>
        <CardTitle>{title}</CardTitle>
        <CardDescription>{description}</CardDescription>
      </CardHeader>
      <CardContent className="grid gap-6">
        {isPending ? (
          <p className="text-sm text-muted-foreground">Cargando…</p>
        ) : blocks.length === 0 ? (
          <p className="flex items-center gap-2 text-sm text-muted-foreground">
            <CalendarOff aria-hidden="true" className="size-4" />
            No hay bloqueos próximos.
          </p>
        ) : (
          <ul className="grid divide-y rounded-lg border">
            {blocks.map((block) => (
              <li key={block.id} className="flex flex-wrap items-center gap-3 px-3 py-2 text-sm">
                <span className="tabular-nums">
                  {formatDateTime(block.starts_at, timezone)} → {formatDateTime(block.ends_at, timezone)}
                </span>
                {block.reason && <span className="text-muted-foreground">· {block.reason}</span>}
                {'employeeId' in scope && block.employee_id === null && (
                  <Badge variant="secondary">Todo el local</Badge>
                )}
                {canEdit && (block.employee_id !== null || 'branchId' in scope) && (
                  <Button
                    variant="ghost"
                    size="icon-sm"
                    className="ml-auto"
                    aria-label="Eliminar bloqueo"
                    onClick={() => setToDelete(block)}
                  >
                    <Trash2 aria-hidden="true" />
                  </Button>
                )}
              </li>
            ))}
          </ul>
        )}

        {canEdit && (
          <form onSubmit={onSubmit} noValidate className="grid gap-4 rounded-lg border border-dashed p-4">
            <h3 className="text-sm font-medium">Añadir bloqueo</h3>
            <div className="grid gap-4 sm:grid-cols-2">
              <FormField label="Desde" error={errors.from_date?.message}>
                <Input type="date" min={today} {...register('from_date')} />
              </FormField>
              <FormField label="Hasta" error={errors.to_date?.message}>
                <Input type="date" min={today} {...register('to_date')} />
              </FormField>
            </div>
            <Controller
              control={control}
              name="all_day"
              render={({ field }) => (
                <div className="flex items-center gap-2">
                  <Checkbox
                    id={`${idPrefix}-all-day`}
                    checked={field.value}
                    onCheckedChange={(on) => field.onChange(on === true)}
                  />
                  <Label htmlFor={`${idPrefix}-all-day`} className="font-normal">
                    Todo el día
                  </Label>
                </div>
              )}
            />
            {!allDay && (
              <div className="grid gap-4 sm:grid-cols-2">
                <FormField label="Hora de inicio" error={errors.from_time?.message}>
                  <Input type="time" {...register('from_time')} />
                </FormField>
                <FormField label="Hora de fin" error={errors.to_time?.message}>
                  <Input type="time" {...register('to_time')} />
                </FormField>
              </div>
            )}
            <FormField label="Motivo (opcional)" error={errors.reason?.message}>
              <Input placeholder="Vacaciones, médico, festivo…" {...register('reason')} />
            </FormField>
            <div className="flex justify-end">
              <Button type="submit" variant="outline" disabled={isSubmitting}>
                {isSubmitting ? 'Guardando…' : 'Añadir bloqueo'}
              </Button>
            </div>
          </form>
        )}

        <ConfirmDialog
          open={toDelete !== null}
          onOpenChange={(open) => !open && setToDelete(null)}
          title="¿Eliminar este bloqueo?"
          description="Esas horas volverán a estar disponibles para reservar."
          pending={remove.isPending}
          onConfirm={confirmDelete}
        />
      </CardContent>
    </Card>
  )
}

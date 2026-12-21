/** Formulario de bloqueos: validación y conversión a lo que espera la API. */
import { z } from 'zod'
import { addDays } from '@/shared/lib/datetime'

export const blockFormSchema = z
  .object({
    from_date: z.string().min(1, 'Elige una fecha'),
    to_date: z.string().min(1, 'Elige una fecha'),
    all_day: z.boolean(),
    from_time: z.string(),
    to_time: z.string(),
    reason: z.string().max(200, 'Máximo 200 caracteres'),
  })
  .refine((v) => v.all_day || (v.from_time && v.to_time), {
    path: ['to_time'],
    message: 'Indica las horas o marca «Todo el día»',
  })
export type BlockFormValues = z.infer<typeof blockFormSchema>

/** Hora local (de la sucursal) a enviar a la API. Todo el día = de 00:00 a 00:00 del día siguiente. */
export function toLocalRange(v: BlockFormValues): { starts_at: string; ends_at: string } {
  return v.all_day
    ? { starts_at: `${v.from_date}T00:00`, ends_at: `${addDays(v.to_date, 1)}T00:00` }
    : { starts_at: `${v.from_date}T${v.from_time}`, ends_at: `${v.to_date}T${v.to_time}` }
}

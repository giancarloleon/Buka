/**
 * Esquemas Zod del área de autenticación.
 *
 * Las reglas replican las del backend para dar feedback inmediato, pero el
 * backend sigue siendo la autoridad: sus errores se muestran en los campos.
 */
import { z } from 'zod'

const email = z.string().trim().min(1, 'Introduce tu email').email('Email no válido')
const newPassword = z.string().min(8, 'Mínimo 8 caracteres').max(128, 'Máximo 128 caracteres')
const displayName = z.string().trim().min(1, 'Campo obligatorio').max(120, 'Máximo 120 caracteres')

export const SLUG_PATTERN = /^[a-z0-9](?:[a-z0-9-]{1,61}[a-z0-9])$/

export const loginSchema = z.object({
  email,
  password: z.string().min(1, 'Introduce tu contraseña'),
})
export type LoginValues = z.infer<typeof loginSchema>

export const businessTypes = [
  { value: 'barbershop', label: 'Barbería' },
  { value: 'hair_salon', label: 'Peluquería' },
  { value: 'sports_court', label: 'Canchas deportivas' },
] as const

export const registerSchema = z.object({
  full_name: displayName,
  email,
  password: newPassword,
  business_name: displayName,
  business_slug: z
    .string()
    .regex(SLUG_PATTERN, 'De 3 a 63 letras minúsculas, números o guiones (sin guion al inicio ni al final)'),
  business_type: z.enum(['barbershop', 'hair_salon', 'sports_court']),
  timezone: z.string().min(1, 'Elige una zona horaria'),
  currency: z.string().regex(/^[A-Z]{3}$/, 'Elige una moneda'),
})
export type RegisterValues = z.infer<typeof registerSchema>

export const forgotPasswordSchema = z.object({ email })
export type ForgotPasswordValues = z.infer<typeof forgotPasswordSchema>

export const resetPasswordSchema = z
  .object({
    new_password: newPassword,
    confirm_password: z.string(),
  })
  .refine((v) => v.new_password === v.confirm_password, {
    path: ['confirm_password'],
    message: 'Las contraseñas no coinciden',
  })
export type ResetPasswordValues = z.infer<typeof resetPasswordSchema>

export const changePasswordSchema = z
  .object({
    current_password: z.string().min(1, 'Introduce tu contraseña actual'),
    new_password: newPassword,
    confirm_password: z.string(),
  })
  .refine((v) => v.new_password === v.confirm_password, {
    path: ['confirm_password'],
    message: 'Las contraseñas no coinciden',
  })
export type ChangePasswordValues = z.infer<typeof changePasswordSchema>

/** Convierte el nombre del negocio en un slug para la URL pública. */
export function slugify(input: string): string {
  return input
    .normalize('NFD')
    .replace(/[\u0300-\u036f]/g, '')
    .toLowerCase()
    .replace(/[^a-z0-9]+/g, '-')
    .replace(/^-+|-+$/g, '')
    .slice(0, 63)
    .replace(/-+$/g, '')
}

// --- Verificación en dos pasos y cambio de email -------------------------------

/** Código de 6 dígitos de la app, o un código de recuperación (`xxxxx-xxxxx`). */
const twoFactorCode = z.string().trim().min(1, 'Introduce el código').max(32, 'Código no válido')
const currentPassword = z.string().min(1, 'Introduce tu contraseña')

export const twoFactorCodeSchema = z.object({ code: twoFactorCode })
export type TwoFactorCodeValues = z.infer<typeof twoFactorCodeSchema>

export const passwordConfirmationSchema = z.object({ password: currentPassword })
export type PasswordConfirmationValues = z.infer<typeof passwordConfirmationSchema>

export const passwordAndCodeSchema = z.object({ password: currentPassword, code: twoFactorCode })
export type PasswordAndCodeValues = z.infer<typeof passwordAndCodeSchema>

export const changeEmailSchema = z.object({ new_email: email, password: currentPassword })
export type ChangeEmailValues = z.infer<typeof changeEmailSchema>

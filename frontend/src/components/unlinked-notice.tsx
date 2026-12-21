import { FormAlert } from '@/features/auth/components/FormAlert'

/** Aviso para una cuenta de empleado sin ficha vinculada (no tiene reservas que gestionar). */
export function UnlinkedNotice() {
  return (
    <FormAlert message="Tu cuenta no está vinculada a ninguna ficha de empleado, así que no tienes reservas que gestionar. Pide al propietario que te vincule desde Equipo." />
  )
}

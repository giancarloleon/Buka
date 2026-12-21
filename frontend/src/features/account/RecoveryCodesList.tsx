import { Copy } from 'lucide-react'
import { toast } from 'sonner'
import { Button } from '@/components/ui/button'

/** Códigos de recuperación recién generados. Solo se muestran esta vez. */
export function RecoveryCodesList({ codes, onDone }: { codes: string[]; onDone: () => void }) {
  const copy = async () => {
    try {
      await navigator.clipboard.writeText(codes.join('\n'))
      toast.success('Códigos copiados')
    } catch {
      toast.error('No se pudieron copiar; anótalos a mano.')
    }
  }

  return (
    <div className="grid gap-4">
      <p className="text-sm">
        Guarda estos códigos en un lugar seguro (un gestor de contraseñas, por ejemplo). Si pierdes el móvil,
        cada uno te deja entrar <strong>una sola vez</strong>. No volveremos a mostrarlos.
      </p>
      <ul
        aria-label="Códigos de recuperación"
        className="grid max-w-sm grid-cols-2 gap-2 rounded-md border bg-muted p-4 font-mono text-sm"
      >
        {codes.map((code) => (
          <li key={code}>{code}</li>
        ))}
      </ul>
      <div className="flex flex-wrap gap-2">
        <Button type="button" variant="outline" onClick={copy}>
          <Copy aria-hidden="true" /> Copiar
        </Button>
        <Button type="button" onClick={onDone}>
          Ya los he guardado
        </Button>
      </div>
    </div>
  )
}

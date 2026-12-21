import { Monitor, Moon, Sun } from 'lucide-react'
import { Button } from '@/components/ui/button'
import { useTheme } from '@/shared/theme/context'
import type { ThemePreference } from '@/shared/theme/theme'

const order: ThemePreference[] = ['system', 'light', 'dark']
const labels: Record<ThemePreference, string> = {
  system: 'Tema: el del sistema',
  light: 'Tema: claro',
  dark: 'Tema: oscuro',
}
const icons = { system: Monitor, light: Sun, dark: Moon }

/** Cambia entre tema del sistema, claro y oscuro. */
export function ThemeToggle() {
  const { preference, setPreference } = useTheme()
  const Icon = icons[preference]
  const next = order[(order.indexOf(preference) + 1) % order.length] ?? 'system'
  return (
    <Button
      variant="ghost"
      size="icon-sm"
      aria-label={`${labels[preference]}. Cambiar a ${labels[next].replace('Tema: ', '').toLowerCase()}`}
      title={labels[preference]}
      onClick={() => setPreference(next)}
    >
      <Icon aria-hidden="true" />
    </Button>
  )
}

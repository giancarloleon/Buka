import {
  CalendarDays,
  CalendarRange,
  CircleUser,
  Contact,
  CreditCard,
  LayoutDashboard,
  LogOut,
  Menu,
  LayoutGrid,
  Scissors,
  Trophy,
  Settings,
  UserCog,
  Users,
} from 'lucide-react'
import { useState } from 'react'
import { NavLink, Outlet, useNavigate } from 'react-router'
import { cn } from 'cn'
import { NativeSelect } from '@/components/native-select'
import { SkipLink } from '@/components/skip-link'
import { ThemeToggle } from '@/components/theme-toggle'
import { Button } from '@/components/ui/button'
import { Sheet, SheetContent, SheetDescription, SheetHeader, SheetTitle } from '@/components/ui/sheet'
import {
  useCanManage,
  useLogout,
  useMe,
  useSwitchTenant,
  useTenants,
  useVocabulary,
} from '@/features/auth/api'
import { VerifyEmailBanner } from '@/features/auth/components/VerifyEmailBanner'
import { PlanBanner } from '@/features/billing/PlanBanner'
import type { Vocabulary } from '@/shared/lib/vocabulary'

const navItems = (v: Vocabulary) => [
  { to: '/app', label: 'Inicio', icon: LayoutDashboard, end: true },
  { to: '/app/agenda', label: 'Agenda', icon: CalendarDays, end: false },
  { to: '/app/calendar', label: 'Calendario', icon: CalendarRange, end: false },
  { to: '/app/customers', label: 'Clientes', icon: Contact, end: false },
  { to: '/app/services', label: v.Services, icon: v.courts ? Trophy : Scissors, end: false },
  { to: '/app/employees', label: v.Resources, icon: v.courts ? LayoutGrid : Users, end: false },
  { to: '/app/team', label: 'Equipo', icon: UserCog, end: false, managersOnly: true },
  { to: '/app/settings', label: 'Configuración', icon: Settings, end: false },
  { to: '/app/billing', label: 'Plan', icon: CreditCard, end: false, managersOnly: true },
  { to: '/app/account', label: 'Mi cuenta', icon: CircleUser, end: false },
]

export function AppLayout() {
  const { data: me } = useMe()
  const logout = useLogout()
  const navigate = useNavigate()
  const canManage = useCanManage()
  const { data: tenants = [] } = useTenants(Boolean(me))
  const switchTenant = useSwitchTenant()
  const [menuOpen, setMenuOpen] = useState(false)
  const vocabulary = useVocabulary()
  const items = navItems(vocabulary).filter((item) => !item.managersOnly || canManage)
  const roleLabels = { owner: 'Propietario', admin: 'Administrador', employee: vocabulary.employeeRole }

  const onLogout = async () => {
    await logout.mutateAsync().catch(() => undefined)
    navigate('/login', { replace: true })
  }

  const tenantSwitcher =
    me?.tenant && tenants.length > 1 ? (
      // Pertenece a varias empresas: puede cambiar la activa.
      <NativeSelect
        aria-label="Empresa activa"
        className="h-8 w-auto max-w-48 text-sm"
        value={me.tenant.id}
        disabled={switchTenant.isPending}
        onChange={(e) => switchTenant.mutate(e.target.value, { onSuccess: () => navigate('/app') })}
      >
        {tenants.map((t) => (
          <option key={t.id} value={t.id}>
            {t.name}
          </option>
        ))}
      </NativeSelect>
    ) : (
      me?.tenant && <span className="truncate text-sm text-muted-foreground">{me.tenant.name}</span>
    )

  return (
    <div className="min-h-svh bg-muted/40">
      <SkipLink />
      <header className="border-b bg-background">
        <div className="mx-auto flex h-14 max-w-6xl items-center gap-3 px-4">
          {/* Móvil: menú lateral con la navegación. */}
          <Button
            variant="ghost"
            size="icon-sm"
            className="md:hidden"
            aria-label="Abrir menú"
            aria-expanded={menuOpen}
            onClick={() => setMenuOpen(true)}
          >
            <Menu aria-hidden="true" />
          </Button>
          <span className="font-semibold tracking-tight">
            Reserva<span className="text-primary">Pro</span>
          </span>
          <div className="hidden min-w-0 sm:block">{tenantSwitcher}</div>
          <div className="ml-auto flex items-center gap-2">
            <div className="hidden text-right text-sm leading-tight sm:block">
              <div className="font-medium">{me?.user.full_name}</div>
              {me?.tenant && (
                <div className="text-xs text-muted-foreground">{roleLabels[me.tenant.role]}</div>
              )}
            </div>
            <ThemeToggle />
            <Button variant="ghost" size="sm" onClick={onLogout} disabled={logout.isPending}>
              <LogOut aria-hidden="true" />
              <span className="hidden sm:inline">Salir</span>
              <span className="sr-only sm:hidden">Salir</span>
            </Button>
          </div>
        </div>
        {/* Escritorio: pestañas. */}
        <nav aria-label="Principal" className="mx-auto hidden max-w-6xl gap-1 overflow-x-auto px-4 md:flex">
          {items.map(({ to, label, icon: Icon, end }) => (
            <NavLink
              key={to}
              to={to}
              end={end}
              className={({ isActive }) =>
                cn(
                  'inline-flex shrink-0 items-center gap-2 border-b-2 px-3 py-2 text-sm font-medium transition-colors',
                  isActive
                    ? 'border-primary text-foreground'
                    : 'border-transparent text-muted-foreground hover:text-foreground',
                )
              }
            >
              <Icon aria-hidden="true" className="size-4" />
              {label}
            </NavLink>
          ))}
        </nav>
      </header>
      <VerifyEmailBanner />
      <PlanBanner />

      <Sheet open={menuOpen} onOpenChange={setMenuOpen}>
        <SheetContent side="left" className="w-72">
          <SheetHeader>
            <SheetTitle>
              Reserva<span className="text-primary">Pro</span>
            </SheetTitle>
            <SheetDescription>
              {me?.user.full_name}
              {me?.tenant && ` · ${roleLabels[me.tenant.role]}`}
            </SheetDescription>
          </SheetHeader>
          <div className="px-4">{tenantSwitcher}</div>
          <nav aria-label="Principal" className="grid gap-1 px-2">
            {items.map(({ to, label, icon: Icon, end }) => (
              <NavLink
                key={to}
                to={to}
                end={end}
                onClick={() => setMenuOpen(false)}
                className={({ isActive }) =>
                  cn(
                    'flex items-center gap-3 rounded-md px-3 py-2.5 text-sm font-medium',
                    isActive
                      ? 'bg-accent text-accent-foreground'
                      : 'text-muted-foreground hover:bg-accent/60',
                  )
                }
              >
                <Icon aria-hidden="true" className="size-4" />
                {label}
              </NavLink>
            ))}
          </nav>
        </SheetContent>
      </Sheet>

      <main id="main" tabIndex={-1} className="mx-auto max-w-6xl px-4 py-6 outline-none md:py-8">
        {me && !me.tenant ? (
          <p role="alert" className="text-muted-foreground">
            Tu cuenta no pertenece a ningún negocio. Pide a un administrador que te invite.
          </p>
        ) : (
          <Outlet />
        )}
      </main>
    </div>
  )
}

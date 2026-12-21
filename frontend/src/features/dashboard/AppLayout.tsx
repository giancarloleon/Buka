import {
  CalendarDays,
  CalendarRange,
  Contact,
  LayoutDashboard,
  LogOut,
  Scissors,
  Settings,
  UserCog,
  Users,
} from 'lucide-react'
import { NavLink, Outlet, useNavigate } from 'react-router'
import { cn } from 'cn'
import { NativeSelect } from '@/components/native-select'
import { Button } from '@/components/ui/button'
import { useCanManage, useLogout, useMe, useSwitchTenant, useTenants } from '@/features/auth/api'

const roleLabels = { owner: 'Propietario', admin: 'Administrador', employee: 'Empleado' } as const

const navItems = [
  { to: '/app', label: 'Inicio', icon: LayoutDashboard, end: true },
  { to: '/app/agenda', label: 'Agenda', icon: CalendarDays, end: false },
  { to: '/app/calendar', label: 'Calendario', icon: CalendarRange, end: false },
  { to: '/app/customers', label: 'Clientes', icon: Contact, end: false },
  { to: '/app/services', label: 'Servicios', icon: Scissors, end: false },
  { to: '/app/employees', label: 'Empleados', icon: Users, end: false },
  { to: '/app/team', label: 'Equipo', icon: UserCog, end: false, managersOnly: true },
  { to: '/app/settings', label: 'Configuración', icon: Settings, end: false },
]

export function AppLayout() {
  const { data: me } = useMe()
  const logout = useLogout()
  const navigate = useNavigate()
  const canManage = useCanManage()
  const { data: tenants = [] } = useTenants(Boolean(me))
  const switchTenant = useSwitchTenant()

  const onLogout = async () => {
    await logout.mutateAsync().catch(() => undefined)
    navigate('/login', { replace: true })
  }

  return (
    <div className="min-h-svh bg-muted/40">
      <header className="border-b bg-background">
        <div className="mx-auto flex h-14 max-w-6xl items-center gap-4 px-4">
          <span className="font-semibold tracking-tight">
            Reserva<span className="text-primary">Pro</span>
          </span>
          {me?.tenant && tenants.length > 1 ? (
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
            me?.tenant && (
              <span className="hidden truncate text-sm text-muted-foreground sm:inline">
                {me.tenant.name}
              </span>
            )
          )}
          <div className="ml-auto flex items-center gap-3">
            <div className="hidden text-right text-sm leading-tight sm:block">
              <div className="font-medium">{me?.user.full_name}</div>
              {me?.tenant && (
                <div className="text-xs text-muted-foreground">{roleLabels[me.tenant.role]}</div>
              )}
            </div>
            <Button variant="ghost" size="sm" onClick={onLogout} disabled={logout.isPending}>
              <LogOut aria-hidden="true" />
              Salir
            </Button>
          </div>
        </div>
        <nav aria-label="Principal" className="mx-auto flex max-w-6xl gap-1 overflow-x-auto px-4">
          {navItems
            .filter((item) => !item.managersOnly || canManage)
            .map(({ to, label, icon: Icon, end }) => (
              <NavLink
                key={to}
                to={to}
                end={end}
                className={({ isActive }) =>
                  cn(
                    'inline-flex items-center gap-2 border-b-2 px-3 py-2 text-sm font-medium transition-colors',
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
      <main className="mx-auto max-w-6xl px-4 py-8">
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

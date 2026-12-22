import { type RouteObject, createBrowserRouter } from 'react-router'
import { RouteError } from '@/components/route-error'
import { GuestOnly, RequireAuth } from '@/features/auth/components/RouteGuards'
import { HomePage } from '@/pages/HomePage'
import { NotFoundPage } from '@/pages/NotFoundPage'

/**
 * Cada pantalla se descarga al visitarla por primera vez (code splitting):
 * la página de inicio y el login no cargan el código del panel.
 */
const pages: RouteObject[] = [
  { path: '/', element: <HomePage /> },
  {
    element: <GuestOnly />,
    children: [
      {
        path: '/login',
        lazy: async () => ({ Component: (await import('@/features/auth/pages/LoginPage')).LoginPage }),
      },
      {
        path: '/register',
        lazy: async () => ({ Component: (await import('@/features/auth/pages/RegisterPage')).RegisterPage }),
      },
      {
        path: '/forgot-password',
        lazy: async () => ({
          Component: (await import('@/features/auth/pages/ForgotPasswordPage')).ForgotPasswordPage,
        }),
      },
    ],
  },
  // Accesibles con o sin sesión: el enlace llega por correo.
  {
    path: '/verificar-email',
    lazy: async () => ({
      Component: (await import('@/features/auth/pages/VerifyEmailPage')).VerifyEmailPage,
    }),
  },
  {
    path: '/confirmar-email',
    lazy: async () => ({
      Component: (await import('@/features/account/pages/ConfirmEmailChangePage')).ConfirmEmailChangePage,
    }),
  },
  {
    path: '/reset-password',
    lazy: async () => ({
      Component: (await import('@/features/auth/pages/ResetPasswordPage')).ResetPasswordPage,
    }),
  },
  {
    path: '/app',
    element: <RequireAuth />,
    children: [
      {
        lazy: async () => ({ Component: (await import('@/features/dashboard/AppLayout')).AppLayout }),
        children: [
          {
            index: true,
            lazy: async () => ({
              Component: (await import('@/features/dashboard/DashboardHome')).DashboardHome,
            }),
          },
          {
            path: 'account',
            lazy: async () => ({
              Component: (await import('@/features/account/pages/AccountPage')).AccountPage,
            }),
          },
          {
            path: 'billing',
            lazy: async () => ({
              Component: (await import('@/features/billing/pages/BillingPage')).BillingPage,
            }),
          },
          {
            path: 'agenda/fijas',
            lazy: async () => ({
              Component: (await import('@/features/series/pages/SeriesPage')).SeriesPage,
            }),
          },
          {
            path: 'calendar',
            lazy: async () => ({
              Component: (await import('@/features/calendar/WeekCalendarPage')).WeekCalendarPage,
            }),
          },
          {
            path: 'agenda',
            lazy: async () => ({ Component: (await import('@/features/bookings/AgendaPage')).AgendaPage }),
          },
          {
            path: 'customers',
            lazy: async () => ({
              Component: (await import('@/features/customers/CustomersPage')).CustomersPage,
            }),
          },
          {
            path: 'customers/:id',
            lazy: async () => ({
              Component: (await import('@/features/customers/CustomerDetailPage')).CustomerDetailPage,
            }),
          },
          {
            path: 'services',
            lazy: async () => ({
              Component: (await import('@/features/services/ServicesPage')).ServicesPage,
            }),
          },
          {
            path: 'employees',
            lazy: async () => ({
              Component: (await import('@/features/employees/EmployeesPage')).EmployeesPage,
            }),
          },
          {
            path: 'employees/:id',
            lazy: async () => ({
              Component: (await import('@/features/employees/EmployeeSchedulePage')).EmployeeSchedulePage,
            }),
          },
          {
            path: 'team',
            lazy: async () => ({ Component: (await import('@/features/team/TeamPage')).TeamPage }),
          },
          {
            path: 'settings',
            lazy: async () => ({
              Component: (await import('@/features/tenant/TenantSettingsPage')).TenantSettingsPage,
            }),
          },
        ],
      },
    ],
  },
  // Enlace de invitación al equipo (con o sin sesión).
  {
    path: '/invitacion',
    lazy: async () => ({
      Component: (await import('@/features/team/AcceptInvitationPage')).AcceptInvitationPage,
    }),
  },
  // Página pública de cada negocio (sin sesión).
  {
    path: '/b/:slug',
    lazy: async () => ({
      Component: (await import('@/features/public-booking/PublicBookingPage')).PublicBookingPage,
    }),
  },
  {
    path: '/b/:slug/reserva/:id',
    lazy: async () => ({
      Component: (await import('@/features/public-booking/ManageBookingPage')).ManageBookingPage,
    }),
  },
  { path: '*', element: <NotFoundPage /> },
]

/** Un único límite de errores envuelve todas las rutas. */
export const routes: RouteObject[] = [{ errorElement: <RouteError />, children: pages }]

export const router = createBrowserRouter(routes)

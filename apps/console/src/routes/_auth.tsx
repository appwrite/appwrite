import { useEffect } from 'react'
import { markConsoleShell } from '@/styles/console-shell'
import { Outlet, createFileRoute, useRouter } from '@tanstack/react-router'
import { ensureConsoleAccountOnAuthRoute } from '@/lib/react-query/hooks/auth'
import { shouldServerRenderAuthPage } from '@/lib/auth-page-ssr'

export const Route = createFileRoute('/_auth')({
  // Guests get `/sign-in` and `/sign-up` as rendered HTML; every other auth
  // page, and any request with a session cookie, keeps the client-only shell.
  ssr: () => shouldServerRenderAuthPage(),
  // Refresh auth only on navigation; intent preloads must not clear guest state.
  preload: false,
  loader: async ({ context, location }) => {
    markConsoleShell()
    if (typeof window !== 'undefined') {
      // MFA route loader owns account/MFA prefetch; skip guest refresh here.
      if (location.pathname !== '/mfa') {
        await ensureConsoleAccountOnAuthRoute(context.queryClient)
      }
    }
    return {
      currentUser: null,
      serverRendered: typeof window === 'undefined',
    }
  },
  component: AuthLayout,
})

function AuthLayout() {
  const router = useRouter()
  const { serverRendered } = Route.useLoaderData()

  // Loaders do not run again in the browser after a server render, and the
  // auth loaders do their work there (Console stylesheet, account refresh,
  // redirect when already signed in). Run them once after hydration.
  useEffect(() => {
    if (!serverRendered) return
    markConsoleShell()
    void router.invalidate()
  }, [serverRendered, router])

  return <Outlet />
}

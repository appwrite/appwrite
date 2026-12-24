import { createFileRoute, isRedirect, redirect } from '@tanstack/react-router'
import { isAppwriteExceptionType } from '@/lib/appwrite/exception'
import { AccountAccessBlockedScreen } from '@/components/global/auth/AccountAccessBlockedScreen'
import { useAuth } from '@/components/global/auth/RequireAuth'
import { ConsoleImpersonationBanner } from '@/components/global/shared/ConsoleImpersonationBanner'
import {
  isOAuthLoginMethod,
  setLastLoginMethod,
} from '@/lib/utils/auth-storage'
import { isPreLaunchModeEnabled } from '@/lib/pre-launch'
import { shouldSkipRootAccountProbe } from '@/lib/console-account-get'
import { requiresConsoleEmailVerification } from '@/lib/post-auth-navigation'
import { searchParamsFromRouterLocation } from '@/lib/table-filters/router-url'
import { isHttpForbiddenError } from '@/lib/utils/error-formatting'
import {
  consoleAccountQueryOptions,
  ensureConsoleAccountQueryData,
} from '@/lib/react-query/hooks/console-account'

/**
 * Console entry (`CONSOLE_ENTRY_PATH`): a blank hop that opens the signed-in
 * visitor's default organization and sends a guest to sign-in. The session
 * cookie is HttpOnly, so only `account.get` from the browser can tell the two
 * apart. Legacy `/console/...` deep links never reach this route: the server
 * rewrites them first (see `legacy-console-path.ts`).
 */
export const Route = createFileRoute('/_public/console')({
  ssr: false,
  loader: async ({ context, location }) => {
    const { queryClient } = context

    // Localhost guests: skip account.get once a guest 401 is cached.
    if (shouldSkipRootAccountProbe()) {
      throw redirect({ to: '/sign-in', replace: true })
    }

    // The organization code downloads while `account.get` is in flight.
    const organizationPrefetch = import('@/lib/organization-overview-prefetch')
    void organizationPrefetch.catch(() => {})

    const account = await ensureConsoleAccountQueryData(queryClient)
    if (!account) {
      const { queryKey } = consoleAccountQueryOptions()
      const queryError = queryClient.getQueryState(queryKey)?.error
      const isMfaRequired = isAppwriteExceptionType(
        queryError,
        'user_more_factors_required',
      )
      const isAccountBlocked = !!queryError && isHttpForbiddenError(queryError)
      // Stay on the hop: the auth guard routes MFA, the page shows the block.
      if (isMfaRequired || isAccountBlocked) return
      throw redirect({ to: '/sign-in', replace: true })
    }

    if (isPreLaunchModeEnabled()) {
      throw redirect({ to: '/init', replace: true })
    }

    const urlParams = searchParamsFromRouterLocation(location)
    const isOAuthCallback =
      urlParams.has('project') ||
      urlParams.has('key') ||
      location.pathname.includes('callback')
    if (isOAuthCallback) {
      const { sdk } = await import('@/lib/appwrite/sdk')
      const session = await sdk.forConsole.account
        .getSession({ sessionId: 'current' })
        .catch(() => null)
      if (session && isOAuthLoginMethod(session.provider)) {
        setLastLoginMethod(session.provider)
      }
    }

    if (requiresConsoleEmailVerification(account)) {
      throw redirect({ to: '/verify-email', replace: true })
    }

    try {
      const { resolveAndPrefetchDefaultOrganization } =
        await organizationPrefetch
      const orgId = await resolveAndPrefetchDefaultOrganization(
        queryClient,
        account,
      )
      // "New project" and "New organization" open from here when no
      // organization is at hand; its overview reads both.
      const create = urlParams.get('create')
      const createOrg = urlParams.get('createOrg')
      throw redirect({
        to: '/organizations/$orgId',
        params: { orgId },
        search: {
          ...(create ? { create } : {}),
          ...(createOrg ? { createOrg } : {}),
        },
        replace: true,
      })
    } catch (error) {
      if (isRedirect(error)) throw error
      throw redirect({ to: '/account', replace: true })
    }
  },
  component: ConsoleEntryPage,
})

function ConsoleEntryPage() {
  const { accountAccessBlocked, isLoading } = useAuth()

  if (!isLoading && accountAccessBlocked) {
    return (
      <div className="flex min-h-svh w-full flex-col bg-background">
        <ConsoleImpersonationBanner sessionOnly />
        <AccountAccessBlockedScreen layout="fill" />
      </div>
    )
  }

  // MFA-pending sessions stay on the blank hop until the auth guard routes them.
  return null
}

import type { QueryClient } from '@tanstack/react-query'
import type { Models } from '@appwrite.io/console'
import {
  getActiveProfileFeatures,
  isCloudProfile,
} from '@/lib/console-profiles'
import { isConsoleImpersonationActive } from '@/lib/console-impersonation'
import { isPreLaunchModeEnabled } from '@/lib/pre-launch'
import { isMarketingPagePath } from '@/lib/marketing/is-marketing-page'
import { isSSORequiredError } from '@/lib/sso-required'
import { isHttpNotFoundError } from '@/lib/utils/error-formatting'
import { EDUCATION_JOIN_PATH } from '@/lib/education/paths'
import {
  isLegacyConsolePath,
  rewriteLegacyConsolePath,
} from '@/lib/legacy-console-path'
import { isZeroAccount } from '@/lib/zero/session'
import { isValidRelativeRedirect } from '@/lib/relative-redirect'

export { isValidRelativeRedirect }

/**
 * Cloud (and any profile with userVerification) requires a verified console
 * email before org/project APIs. Unverified sessions must stay on /verify-email.
 */
export function requiresConsoleEmailVerification(
  account:
    | (Pick<Models.User, 'emailVerification'> & { labels?: string[] })
    | null
    | undefined,
): boolean {
  if (!account) return false
  // The anonymous owner of a Zero project has no email; claiming verifies one.
  if (isZeroAccount(account)) return false
  return (
    getActiveProfileFeatures().userVerification && !account.emailVerification
  )
}

// `/join` is intentionally absent: invitations work with or without a session,
// so they remain valid destinations after signing in.
const AUTH_PAGE_PATHS = [
  '/sign-in',
  '/sign-up',
  '/recovery',
  '/sso',
  '/reset',
  '/mfa',
  '/verify-email',
  '/auth/magic-url',
] as const

function normalizeRedirectPathname(redirect: string): string {
  const pathname = redirect.split('?')[0]?.split('#')[0] ?? redirect
  return pathname.replace(/\/+$/, '') || '/'
}

function isAuthPagePath(pathname: string): boolean {
  const normalized = normalizeRedirectPathname(pathname)
  return (AUTH_PAGE_PATHS as readonly string[]).includes(normalized)
}

// OAuth2 server flows (consent / device). When a user authenticates only to
// authorize an application, post-auth navigation does not provision anything:
// it returns them to the flow at once. On single-tenant profiles org creation
// also throws ("supports only one organization"), which would otherwise abort
// the whole authorization after the account is already created. On Cloud the
// flow's own screen creates the first organization instead, see
// `provisionOrganizationForAuthorization`.
const OAUTH2_FLOW_PATHS = ['/oauth2/consent', '/oauth2/device'] as const

export function isOAuth2FlowRedirect(redirect?: string): boolean {
  if (!redirect) return false
  const normalized = normalizeRedirectPathname(redirect)
  return (OAUTH2_FLOW_PATHS as readonly string[]).includes(normalized)
}

/**
 * Create the first organization of an account while it authorizes an app.
 *
 * An account made to connect an AI assistant can finish without ever opening
 * the Console, which is where its first organization is otherwise created.
 * The assistant is then left with nowhere to create a project. Every Cloud
 * account gets one, so the consent and device screens create it while they
 * are open. Never throws: the authorization must not depend on it.
 */
export async function provisionOrganizationForAuthorization(
  queryClient: QueryClient,
  account: Models.User<Models.Preferences>,
): Promise<void> {
  if (!isCloudProfile()) return
  if (isZeroAccount(account) || requiresConsoleEmailVerification(account)) {
    return
  }
  // An operator viewing the Console as someone must not create anything for them.
  if (isConsoleImpersonationActive(account)) return
  try {
    const { ensurePersonalOrg } = await import('@/lib/ensure-personal-org')
    await ensurePersonalOrg(queryClient)
  } catch (error) {
    console.warn('Could not create the first organization:', error)
  }
}

/**
 * Returns a post-auth redirect only for console destinations. Marketing pages,
 * auth pages, and `/` fall back to the default org console route.
 */
export function resolvePostAuthRedirect(redirect?: string): string | undefined {
  if (isPreLaunchModeEnabled()) return '/init'
  if (!redirect || !isValidRelativeRedirect(redirect)) return undefined

  const pathname = normalizeRedirectPathname(redirect)
  if (pathname === '/') return undefined
  if (isAuthPagePath(pathname)) return undefined
  if (isMarketingPagePath(pathname)) return undefined

  return redirect
}

/**
 * Destination after a magic URL sign-in, `/` when the link names none or an
 * unsafe one. Links may carry a legacy `/console/...` path, which the server
 * only rewrites on a document load, so it is rewritten here. A fragment is
 * dropped: route navigation carries only the path and query.
 */
export function resolveMagicUrlRedirect(redirect?: string | null): string {
  let destination = redirect || undefined
  if (destination && isValidRelativeRedirect(destination)) {
    const url = new URL(destination, 'https://console.invalid')
    destination = isLegacyConsolePath(url.pathname)
      ? `${rewriteLegacyConsolePath(url.pathname, url.search)}${url.search}`
      : destination.split('#')[0]
  }
  return resolvePostAuthRedirect(destination) ?? '/'
}

/**
 * Split a validated relative redirect into the `{ to, search }` shape TanStack
 * Router needs. Passing a URL with a query string directly as `to` drops the
 * search params - which would lose OAuth2 params like `client_id` (consent) or
 * `user_code` (device) when returning to the flow after sign-up / verification.
 */
export function toRedirectNavigateOptions(
  redirect: string,
):
  | { to: string; search: Record<string, string> }
  | { href: string; reloadDocument: true } {
  const url = new URL(redirect, 'http://localhost')
  if (
    isValidRelativeRedirect(redirect) &&
    url.origin === 'http://localhost' &&
    (url.pathname === '/oauth2/consent' || url.pathname === '/auth/preview')
  ) {
    // Native raw requests must not pass through parsed search serialization:
    // it collapses repeated resources and quotes JSON-like state/RAR strings
    // and custom project IDs like `1e3`, which these pages read as sent.
    // href without to uses the installed router's direct document navigation.
    return { href: redirect, reloadDocument: true }
  }
  return {
    to: url.pathname,
    search: Object.fromEntries(url.searchParams),
  }
}

async function prefetchOrganizationOverviewSafe(
  queryClient: QueryClient,
  orgId: string,
): Promise<void> {
  try {
    const { prefetchOrganizationOverviewData } = await import(
      '@/lib/organization-overview-prefetch'
    )
    await prefetchOrganizationOverviewData(queryClient, orgId)
  } catch (error) {
    // An organization that requires single sign-on refuses a session from
    // another sign-in: opening it sends the person to /sso with this path.
    if (isSSORequiredError(error)) return
    if (!isHttpNotFoundError(error)) throw error
  }
}

/**
 * Prefetch org overview data before navigating after sign-in / sign-up.
 * Never throws for stale org prefs or missing org resources - navigation should
 * still proceed and route loaders can recover.
 */
export async function prefetchPostAuthDestination(
  queryClient: QueryClient,
  account: Models.User,
  redirect?: string,
): Promise<void> {
  // Authorizing an OAuth2 app: skip org provisioning/prefetch entirely.
  if (isOAuth2FlowRedirect(redirect)) return
  // Claiming a transfer offers its own choice of organization, so a new account
  // does not get a starter organization and project it did not ask for.
  if (redirect && normalizeRedirectPathname(redirect) === '/transfer') {
    return
  }
  // Education enrollment provisions its own organization after verifying GitHub.
  if (redirect && normalizeRedirectPathname(redirect) === EDUCATION_JOIN_PATH) {
    return
  }
  if (isPreLaunchModeEnabled()) return

  const {
    parseOrganizationIdFromPath,
    resolveAndPrefetchDefaultOrganization,
  } = await import('@/lib/organization-overview-prefetch')

  const resolvedRedirect = resolvePostAuthRedirect(redirect)
  if (resolvedRedirect) {
    const orgIdFromPath = parseOrganizationIdFromPath(resolvedRedirect)
    if (orgIdFromPath) {
      await prefetchOrganizationOverviewSafe(queryClient, orgIdFromPath)
      return
    }
  }

  try {
    await resolveAndPrefetchDefaultOrganization(queryClient, account)
  } catch (error) {
    if (!isHttpNotFoundError(error)) return
    const { resolvePostAuthOrganizationId } = await import(
      '@/lib/ensure-personal-org'
    )
    const orgId = await resolvePostAuthOrganizationId()
    await prefetchOrganizationOverviewSafe(queryClient, orgId)
  }
}

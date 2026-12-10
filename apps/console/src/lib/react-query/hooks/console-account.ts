/**
 * Thin console-account React Query helpers that do not import the monolithic
 * `@appwrite.io/console` SDK or the 4k-line `auth.ts` hooks module.
 *
 * Re-exported from `./auth` for backwards compatibility.
 */

import { queryOptions, type QueryClient } from '@tanstack/react-query'
import type { Models } from '@appwrite.io/console'
import { isAppwriteExceptionType } from '@/lib/appwrite/exception'
import {
  clearConsoleAccountCache,
  getConsoleAccountSync,
  getConsoleAccountUnauthenticatedError,
  setConsoleAccountCache,
} from '@/lib/console-account-cache'
import {
  fetchConsoleAccount,
  getConsoleAccountFromSingleton,
  hasLikelyConsoleSession,
  type FetchConsoleAccountOptions,
} from '@/lib/console-account-get'
import { getConsoleAccountQueryRevision } from '@/lib/console-impersonation'
import { isHttpUnauthorizedError } from '@/lib/utils/error-formatting'

export type ConsoleAccountCache = { prefs?: Record<string, unknown> }

/**
 * Account is cached under `['account', 'console', consoleImpersonationRevision]`.
 * `getQueryData(['account', 'console'])` never matches - use prefix query (see useSidebarCollapsed).
 */
export function getConsoleAccountFromCache(
  queryClient: QueryClient,
): ConsoleAccountCache | undefined {
  const rows = queryClient.getQueriesData<ConsoleAccountCache>({
    queryKey: ['account', 'console'],
  })
  for (const [, data] of rows) {
    if (data) return data
  }
  return undefined
}

/** Account query stays fresh for the session; only explicit invalidation refetches. */
export const CONSOLE_ACCOUNT_STALE_TIME_MS = Number.POSITIVE_INFINITY

/** Keep settled account state for the session (including guest 401). */
export const CONSOLE_ACCOUNT_GC_TIME_MS = Number.POSITIVE_INFINITY

export type { FetchConsoleAccountOptions }
export {
  fetchConsoleAccount,
  getConsoleAccountFromSingleton as getConsoleAccountSync,
} from '@/lib/console-account-get'
export { clearConsoleAccountCache, setConsoleAccountCache }

export function isConsoleAccountUser(value: unknown): value is Models.User {
  return !!value && typeof value === 'object' && '$id' in value
}

/** Write account to both the module singleton and every cached React Query entry. */
export function commitConsoleAccountToCaches(
  queryClient: QueryClient,
  account: Models.User,
  revision: number = getConsoleAccountQueryRevision(),
): void {
  setConsoleAccountCache(account, revision)
  queryClient.setQueriesData<Models.User>(
    { queryKey: ['account', 'console'] },
    account,
  )
}

/**
 * Console `account.get` - shared by route loaders (prefetch prefs before child
 * loaders) and auth UI. Pass `revision` from `useConsoleImpersonationRevision` when
 * overriding `queryFn` in components.
 */
export function consoleAccountQueryOptions(options?: { revision?: number }) {
  const revision = options?.revision ?? getConsoleAccountQueryRevision()
  return queryOptions({
    queryKey: ['account', 'console', revision],
    queryFn: () => fetchConsoleAccount({ revision }),
    staleTime: CONSOLE_ACCOUNT_STALE_TIME_MS,
    gcTime: CONSOLE_ACCOUNT_GC_TIME_MS,
    retry: false,
    // A guest 401 has no data, so each newly mounted `useAuth()` would refetch
    // it and flip `isLoading`, unmounting and remounting itself in a loop.
    retryOnMount: false,
    refetchOnMount: false,
    refetchOnWindowFocus: false,
    refetchOnReconnect: false,
    enabled: typeof window !== 'undefined',
    placeholderData: () =>
      getConsoleAccountSync(revision) as Models.User | undefined,
  })
}

export function isConsoleAccountQuerySettled(
  queryClient: QueryClient,
  revision?: number,
): boolean {
  const { queryKey } = consoleAccountQueryOptions({ revision })
  const state = queryClient.getQueryState(queryKey)
  return state?.status === 'success' || state?.status === 'error'
}

export function isConsoleMfaRequiredError(error: unknown): boolean {
  return isAppwriteExceptionType(error, 'user_more_factors_required')
}

/** Drop module singleton + React Query account entries (e.g. before MFA challenge). */
export function purgeConsoleAccountCaches(queryClient: QueryClient): void {
  clearConsoleAccountCache()
  void queryClient.cancelQueries({ queryKey: ['account', 'console'] })
  queryClient.removeQueries({ queryKey: ['account', 'console'] })
}

/** True while sign-out is in progress (covers SPA auth redirects / UI thrash). */
let consoleSigningOut = false

export function isConsoleSigningOut(): boolean {
  return consoleSigningOut
}

export function setConsoleSigningOut(value: boolean): void {
  consoleSigningOut = value
}

/** Guest 401 may be cached while a session cookie exists (e.g. right after sign-in). */
export function shouldRevalidateConsoleAccount(
  queryClient: QueryClient,
  revision: number = getConsoleAccountQueryRevision(),
): boolean {
  const cachedAccount = getConsoleAccountFromCache(queryClient)
  if (cachedAccount && isConsoleAccountUser(cachedAccount)) return false

  if (getConsoleAccountUnauthenticatedError(revision)) return true

  const { queryKey } = consoleAccountQueryOptions({ revision })
  const state = queryClient.getQueryState(queryKey)
  if (state?.status === 'error' && isHttpUnauthorizedError(state.error)) {
    return true
  }
  if (state?.status === 'error' && isConsoleMfaRequiredError(state.error)) {
    return true
  }

  return false
}

/** Auth routes: also fetch when a session exists but account is not in any cache yet. */
export function shouldRevalidateConsoleAccountOnAuthRoute(
  queryClient: QueryClient,
  revision: number = getConsoleAccountQueryRevision(),
): boolean {
  if (shouldRevalidateConsoleAccount(queryClient, revision)) return true
  if (!hasLikelyConsoleSession()) return false

  const { queryKey } = consoleAccountQueryOptions({ revision })
  const hasAccount =
    getConsoleAccountFromSingleton(revision) ??
    queryClient.getQueryData<Models.User>(queryKey)
  return !hasAccount
}

/**
 * Force a fresh `account.get`, then sync the module singleton and React Query.
 * Use after sign-in, sign-up, MFA, and when clearing stale guest cache on auth pages.
 */
export async function refreshConsoleAccountAfterAuth(
  queryClient: QueryClient,
): Promise<Models.User> {
  purgeConsoleAccountCaches(queryClient)
  const revision = getConsoleAccountQueryRevision()
  const account = await fetchConsoleAccount({ revision, force: true })
  commitConsoleAccountToCaches(queryClient, account, revision)
  return account
}

export async function ensureConsoleAccountOnAuthRoute(
  queryClient: QueryClient,
): Promise<void> {
  if (!shouldRevalidateConsoleAccountOnAuthRoute(queryClient)) return
  try {
    await refreshConsoleAccountAfterAuth(queryClient)
  } catch {
    // Guest on auth pages is expected.
  }
}

/** Prefetch or refresh console account for protected route loaders. */
export async function ensureConsoleAccountQueryData(
  queryClient: QueryClient,
): Promise<Models.User | undefined> {
  if (shouldRevalidateConsoleAccountOnAuthRoute(queryClient)) {
    try {
      return await refreshConsoleAccountAfterAuth(queryClient)
    } catch {
      return undefined
    }
  }

  try {
    return await queryClient.ensureQueryData(consoleAccountQueryOptions())
  } catch {
    return undefined
  }
}

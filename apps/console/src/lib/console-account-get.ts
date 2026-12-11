import type { Models } from '@appwrite.io/console'
import { getApiEndpoint } from '@/lib/appwrite/endpoint'
import {
  createAppwriteExceptionLike,
  isAppwriteExceptionType,
} from '@/lib/appwrite/exception'
import {
  getConsoleAccountQueryRevision,
  readConsoleImpersonationTargetUserId,
} from '@/lib/console-impersonation'
import {
  clearConsoleAccountCache,
  clearConsoleAccountInflight,
  clearConsoleAccountUnauthenticatedError,
  getConsoleAccountInflight,
  getConsoleAccountSync,
  getConsoleAccountUnauthenticatedError,
  setConsoleAccountCache,
  setConsoleAccountInflight,
  setConsoleAccountUnauthenticatedError,
} from '@/lib/console-account-cache'
import { CONSOLE_SESSION_COOKIE_NAME } from '@/lib/console-session-cookie'
import { getActiveLanguage } from '@/lib/i18n/active-language'
import { isLocalDevelopmentHost } from '@/lib/sentry/environment-shared'
import { isHttpUnauthorizedError } from '@/lib/utils/error-formatting'

type RawConsoleAccountGet = () => Promise<Models.User>

let rawConsoleAccountGet: RawConsoleAccountGet | null = null

/**
 * Lightweight session probe (no SDK import) so we can bypass cached guest 401s
 * after `createEmailPasswordSession` / OAuth when a cookie already exists.
 */
export function hasLikelyConsoleSession(): boolean {
  if (typeof window === 'undefined') return false

  try {
    const cookieFallback = window.localStorage.getItem('cookieFallback')
    if (cookieFallback) {
      const parsed = JSON.parse(cookieFallback) as Record<string, string>
      const session = parsed[CONSOLE_SESSION_COOKIE_NAME]
      if (typeof session === 'string' && session.trim()) return true
    }
  } catch {
    /* private mode / invalid JSON */
  }

  return document.cookie.includes(`${CONSOLE_SESSION_COOKIE_NAME}=`)
}

/**
 * Skip `account.get` on `/` only for localhost guests we already resolved.
 * Production session cookies are HttpOnly, so {@link hasLikelyConsoleSession}
 * is false even when signed in. Those visits stay on `/` and always probe.
 *
 * Local HttpOnly sessions match production (probe once). Skip only when the
 * singleton already holds a guest 401 so repeat `/` visits avoid extra calls.
 */
export function shouldSkipRootAccountProbe(): boolean {
  if (typeof window === 'undefined') return true
  if (hasLikelyConsoleSession()) return false

  let isLocalHost = false
  try {
    isLocalHost = isLocalDevelopmentHost(window.location.hostname)
  } catch {
    return false
  }
  if (!isLocalHost) return false

  const revision = getConsoleAccountQueryRevision()
  if (getConsoleAccountSync(revision)) return false
  return Boolean(getConsoleAccountUnauthenticatedError(revision))
}

/** Called once from `sdk.ts` so every `account.get` shares the same singleton. */
export function registerConsoleAccountGet(fn: RawConsoleAccountGet): void {
  rawConsoleAccountGet = fn
}

/** Partial auth (MFA pending) is not a guest session - do not cache or replay as 401. */
function isConsoleMfaRequiredError(error: unknown): boolean {
  return isAppwriteExceptionType(error, 'user_more_factors_required')
}

/**
 * Lightweight `GET /v1/account` fallback used on marketing/docs/guest pages
 * before `sdk.ts` (and the monolithic `@appwrite.io/console` bundle) is loaded.
 * Mirrors the exact headers, credentials, cookieFallback handling, and error
 * shape of `sdk.forConsole.account.get()`.
 */
async function fetchConsoleAccountDirect(): Promise<Models.User> {
  const endpoint = getApiEndpoint().replace(/\/$/, '')
  const headers: Record<string, string> = {
    'X-Appwrite-Project': 'console',
    'X-Appwrite-Response-Format': '2.9.0',
  }

  const locale = getActiveLanguage()
  if (locale) {
    headers['X-Appwrite-Locale'] = locale
  }

  const impersonateUserId = readConsoleImpersonationTargetUserId()
  if (impersonateUserId) {
    headers['X-Appwrite-Impersonate-User-Id'] = impersonateUserId
  }

  if (typeof window !== 'undefined') {
    try {
      const cookieFallback = window.localStorage.getItem('cookieFallback')
      if (cookieFallback) {
        headers['X-Fallback-Cookies'] = cookieFallback
      }
    } catch {
      // Private mode or restricted storage
    }
  }

  const response = await fetch(`${endpoint}/account`, {
    method: 'GET',
    credentials: 'include',
    headers,
  })

  const fallbackCookies = response.headers.get('X-Fallback-Cookies')
  if (fallbackCookies && typeof window !== 'undefined') {
    try {
      window.localStorage.setItem('cookieFallback', fallbackCookies)
    } catch {
      // Ignore storage failures
    }
  }

  const contentType = response.headers.get('content-type') || ''
  const isJson = contentType.includes('application/json')
  const rawText = await response.text()
  const payload = isJson && rawText ? (JSON.parse(rawText) as Record<string, unknown>) : null

  if (!response.ok) {
    const message =
      (payload && typeof payload.message === 'string' && payload.message) ||
      response.statusText ||
      'Request failed'
    const code =
      (payload && typeof payload.code === 'number' && payload.code) ||
      response.status
    const type =
      (payload && typeof payload.type === 'string' && payload.type) || ''
    throw createAppwriteExceptionLike(message, code, type, rawText)
  }

  return payload as unknown as Models.User
}

function shouldCacheConsoleAccountUnauthenticatedError(error: unknown): boolean {
  if (!isHttpUnauthorizedError(error)) return false
  return !isConsoleMfaRequiredError(error)
}

export type FetchConsoleAccountOptions = {
  revision?: number
  /** Bypass cache (sign-in, impersonation exit, explicit debug refresh). */
  force?: boolean
}

/**
 * App-wide singleton for console `account.get`.
 * One network request per revision until `force` or session reset.
 */
export async function fetchConsoleAccount(
  revisionOrOptions?: number | FetchConsoleAccountOptions,
): Promise<Models.User> {
  const accountGet = rawConsoleAccountGet ?? fetchConsoleAccountDirect

  let revision = getConsoleAccountQueryRevision()
  let force = false
  if (typeof revisionOrOptions === 'number') {
    revision = revisionOrOptions
  } else if (revisionOrOptions) {
    revision = revisionOrOptions.revision ?? revision
    force = revisionOrOptions.force ?? false
  }

  if (!force) {
    const cached = getConsoleAccountSync(revision)
    if (cached) return cached

    const cachedUnauthenticated = getConsoleAccountUnauthenticatedError(revision)
    // First probe still runs when nothing is cached (HttpOnly session cookies
    // are invisible to JS). After a guest 401, replay it. Sign-in and
    // impersonation pass `force: true`.
    if (cachedUnauthenticated) {
      throw cachedUnauthenticated
    }
  } else {
    clearConsoleAccountCache(revision)
  }

  const existing = getConsoleAccountInflight(revision)
  if (existing) return existing

  const promise = accountGet()
    .then((account) => {
      setConsoleAccountCache(account, revision)
      clearConsoleAccountUnauthenticatedError(revision)
      return account
    })
    .catch((error) => {
      if (shouldCacheConsoleAccountUnauthenticatedError(error)) {
        setConsoleAccountUnauthenticatedError(revision, error)
      }
      throw error
    })
    .finally(() => {
      clearConsoleAccountInflight(revision, promise)
    })
  setConsoleAccountInflight(revision, promise)
  return promise
}

export function getConsoleAccountFromSingleton(
  revision: number = getConsoleAccountQueryRevision(),
): Models.User | undefined {
  return getConsoleAccountSync(revision)
}

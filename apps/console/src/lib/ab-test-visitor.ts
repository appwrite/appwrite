import { createIsomorphicFn } from '@tanstack/react-start'
import { getRequestHeader, setCookie } from '@tanstack/react-start/server'
import {
  AB_TESTS,
  AB_TESTS_PREFS_KEY,
  getAbTestControl,
  getAbTestCookieExpiry,
  getAbTestCookieName,
  isAbTestRunning,
  mergeAbTestPrefs,
  pickAbTestVariant,
  readAbTestCookie,
  type AbTest,
} from '@/lib/ab-tests'
import { classifyAgentUserAgent } from '@/lib/agent-user-agent'

/**
 * The variant of a visitor test (`unit: 'visitor'`) this guest sees: the one
 * its cookie keeps, else a new random pick that the cookie then keeps. Outside
 * the window, and for crawlers and agents, it is the control and nothing is
 * kept, so search engines index the control. Server APIs stay inside
 * `.server()` so the client bundle does not import them.
 */
export const resolveVisitorVariant = createIsomorphicFn()
  .server((test: AbTest): string => {
    if (!isAbTestRunning(test)) return getAbTestControl(test)
    try {
      if (
        classifyAgentUserAgent(getRequestHeader('user-agent')).kind !== 'human'
      ) {
        return getAbTestControl(test)
      }
      const kept = readAbTestCookie(test, getRequestHeader('cookie'))
      if (kept) return kept
      const variant = pickAbTestVariant(test)
      setCookie(getAbTestCookieName(test), variant, {
        path: '/',
        expires: getAbTestCookieExpiry(test),
        sameSite: 'lax',
        secure: process.env.NODE_ENV === 'production',
      })
      return variant
    } catch {
      return getAbTestControl(test)
    }
  })
  .client((test: AbTest): string => {
    if (!isAbTestRunning(test)) return getAbTestControl(test)
    if (classifyAgentUserAgent(navigator.userAgent).kind !== 'human') {
      return getAbTestControl(test)
    }
    const kept = readAbTestCookie(test, document.cookie)
    if (kept) return kept
    const variant = pickAbTestVariant(test)
    const secure = window.location.protocol === 'https:' ? '; Secure' : ''
    document.cookie = `${getAbTestCookieName(test)}=${variant}; Path=/; Expires=${getAbTestCookieExpiry(test).toUTCString()}; SameSite=Lax${secure}`
    return variant
  })

/** The visitor tests this browser was split into, from their cookies. */
export function readVisitorAbTestPicks(
  cookieHeader: string = typeof document === 'undefined' ? '' : document.cookie,
): Record<string, string> {
  const picks: Record<string, string> = {}
  for (const test of AB_TESTS) {
    if (test.unit !== 'visitor') continue
    const variant = readAbTestCookie(test, cookieHeader)
    if (variant) picks[test.id] = variant
  }
  return picks
}

const NEW_ACCOUNT_MS = 24 * 60 * 60 * 1000

/**
 * Record on a new account the visitor tests this browser saw as a guest, so a
 * test's report can follow its sign-ups to activation and payment. Only for an
 * account created in the last day, like sign-up sources, and best effort: a
 * failure tries again on the next load.
 */
export async function recordVisitorAbTests(account: {
  $createdAt: string
  prefs?: unknown
}): Promise<void> {
  if (Date.parse(account.$createdAt) < Date.now() - NEW_ACCOUNT_MS) return
  const picks = readVisitorAbTestPicks()
  if (Object.keys(picks).length === 0) return
  const cached = (account.prefs ?? {}) as Record<string, unknown>
  if (mergeAbTestPrefs(cached[AB_TESTS_PREFS_KEY], picks) === null) return

  try {
    const { changeAccountPrefs } = await import('@/lib/react-query/hooks/auth')
    await changeAccountPrefs((latest) => {
      const merged = mergeAbTestPrefs(latest[AB_TESTS_PREFS_KEY], picks)
      return merged === null
        ? latest
        : { ...latest, [AB_TESTS_PREFS_KEY]: merged }
    }, 'ab-tests')
  } catch {
    // Never block sign-up; the next load tries again.
  }
}

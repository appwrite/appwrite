/**
 * A/B tests: every split the Console runs, in one list.
 *
 * Accounts are split by a hash of the test id and the account id, so a person
 * sees the same variant on every device and the reports can recompute who got
 * what. Pages guests see (the homepage) split visitors instead: the first view
 * picks a variant at random and a cookie keeps it, and a new account records
 * it in its prefs so the reports can follow it to activation and payment.
 * Outside a test's window everyone gets its control and events report `none`.
 *
 * Debug → A/B tests lists every test with its window and your variant, and
 * picks another variant for this browser. A picked variant also applies
 * outside the window and is never reported as an exposure.
 *
 * It imports only React, so unit tests and e2e specs can read it as is.
 */

import { useSyncExternalStore } from 'react'

export type AbTestVariant = {
  id: string
  description: string
}

export type AbTest = {
  id: string
  name: string
  description: string
  /** Control first: what everyone gets outside the window. */
  variants: readonly [AbTestVariant, ...AbTestVariant[]]
  /** ISO time the split starts. */
  startsAt?: string
  /** ISO time the split ends. */
  endsAt?: string
  /** Scheduled task that reports on it. */
  report?: string
  /**
   * Who is split: `account` (default) by the account id hash, `visitor` at
   * random on a guest's first view, kept in a cookie (see `ab-test-visitor`).
   */
  unit?: 'account' | 'visitor'
}

/**
 * Which way into the upgrade page a Free organization gets beside the
 * account menu's Upgrade button, which both variants keep. It follows
 * `upgrade-entry-2026-12` (December 6 to 20, 2026: header, column or both),
 * where the column variant had no button in the account menu. Its scheduled
 * report recomputes each account's variant with the same hash in SQL, so
 * change `id` or the variants only together with it.
 */
export const UPGRADE_COLUMN_TEST: AbTest = {
  id: 'upgrade-column-2026-12',
  name: 'Upgrade column',
  description:
    'Free organizations whose members can see billing: the header Upgrade button, or the plan usage column beside the projects list. Both keep the Upgrade button in the account menu.',
  variants: [
    {
      id: 'header',
      description: 'Header Upgrade button and the account menu one, as before.',
    },
    {
      id: 'column',
      description:
        'Plan usage column and the account menu Upgrade button; no header Upgrade button.',
    },
  ],
  startsAt: '2026-12-23T20:00:00Z',
  endsAt: '2027-01-06T20:00:00Z',
  report: 'ab-tests-dashboard',
}

/**
 * The homepage hero title guests see. Its scheduled report reads the variant
 * new accounts recorded in their prefs (`console.abTests`), so change `id` or
 * the variant ids only together with it.
 */
export const HOME_HERO_TEST: AbTest = {
  id: 'home-hero-2026-12',
  name: 'Homepage hero title',
  description:
    'Guests on the homepage: the hero title. New accounts record their variant, which the report follows to activation and payment.',
  unit: 'visitor',
  variants: [
    {
      id: 'cloud',
      description: '"The open-source cloud for agents & devs", as before.',
    },
    { id: 'team', description: '"Build like a team of hundreds".' },
    {
      id: 'backend',
      description: '"Backend and hosting for everything you build".',
    },
    { id: 'agent', description: '"Ship what your AI agent builds".' },
    { id: 'factory', description: '"Your software factory starts here".' },
    {
      id: 'open-factory',
      description: '"The open-source software factory".',
    },
  ],
  startsAt: '2026-12-13T00:00:00Z',
  endsAt: '2027-01-12T00:00:00Z',
  report: 'ab-tests-dashboard',
}

/**
 * The homepage products section guests see. It runs beside `HOME_HERO_TEST` on
 * the same page: each picks its variant on its own, so every hero title is
 * spread evenly over these designs. Its scheduled report reads the variant new
 * accounts recorded in their prefs (`console.abTests`) and follows them to
 * activation, usage and payment, so change `id` or the variant ids only
 * together with it.
 */
export const HOME_PRODUCTS_TEST: AbTest = {
  id: 'home-products-2026-12',
  name: 'Homepage products section',
  description:
    'Guests on the homepage: the design of the products section. New accounts record their variant, which the report follows to activation, usage and payment.',
  unit: 'visitor',
  variants: [
    {
      id: 'board',
      description: 'The bento with one tile per product, as before.',
    },
    {
      id: 'corners',
      description:
        'Categories in the four corners, one large piece of the product in the middle.',
    },
    {
      id: 'stack',
      description:
        'The platform as four stacked layers, with the product lifted out of its layer.',
    },
    {
      id: 'spines',
      description: 'A shelf of thirteen spines that slide open.',
    },
    {
      id: 'anatomy',
      description: 'One online shop, with the part the product runs lit up.',
    },
    { id: 'terminal', description: 'A terminal interface with a menu.' },
    {
      id: 'phone',
      description:
        'Large product names, with a phone that follows the pointer.',
    },
  ],
  startsAt: '2026-12-24T21:30:00Z',
  endsAt: '2027-01-23T21:30:00Z',
  report: 'ab-tests-dashboard',
}

/**
 * What earns credits in the onboarding flow. Accounts created in the window
 * are split, and keep their variant after it so credits offered stay offered;
 * accounts created outside it get control. Cloud pays either group
 * (`POST /v1/account/rewards`), one per account and organization. Its report
 * recomputes the variant with the same hash, so change `id` or the variants
 * only together with it.
 */
export const ONBOARDING_CREDITS_TEST: AbTest = {
  id: 'onboarding-credits-2026-12',
  name: 'Onboarding credits',
  description:
    "New accounts in the onboarding flow: credits for the community actions on the first step, or for connecting a coding agent over MCP and the project's first API request.",
  variants: [
    {
      id: 'community',
      description: '$2 per community action, up to $10, as before.',
    },
    {
      id: 'activation',
      description:
        "$5 for connecting a coding agent over MCP and $5 for the project's first API request; no community credits.",
    },
  ],
  startsAt: '2026-12-15T14:00:00Z',
  endsAt: '2026-12-29T14:00:00Z',
  report: 'ab-tests-dashboard',
}

/**
 * The currency the upgrade flow prices and bills a new paid plan in; variant
 * ids are ISO 4217 codes. Not scheduled: the empty window keeps everyone on
 * USD until a real `startsAt` and `endsAt` start the split. Cloud records the
 * currency sent on each organization (`billingCurrency`).
 */
export const BILLING_CURRENCY_TEST: AbTest = {
  id: 'billing-currency',
  name: 'Billing currency',
  description:
    'Accounts upgrading or creating a paid organization: the currency plans are priced and billed in. A plan not priced in it falls back to USD.',
  variants: [
    { id: 'USD', description: 'US dollars, as before.' },
    { id: 'EUR', description: 'Euros.' },
    { id: 'GBP', description: 'Pounds sterling.' },
  ],
  startsAt: '2026-12-24T00:00:00Z',
  endsAt: '2026-12-24T00:00:00Z',
}

/** Every A/B test, running or not. Keep ended ones until their code is gone. */
export const AB_TESTS: readonly AbTest[] = [
  UPGRADE_COLUMN_TEST,
  HOME_HERO_TEST,
  HOME_PRODUCTS_TEST,
  ONBOARDING_CREDITS_TEST,
  BILLING_CURRENCY_TEST,
]

export type AbTestStatus = 'scheduled' | 'running' | 'ended'

export function getAbTestStatus(test: AbTest, now = Date.now()): AbTestStatus {
  if (test.startsAt && now < Date.parse(test.startsAt)) return 'scheduled'
  if (test.endsAt && now >= Date.parse(test.endsAt)) return 'ended'
  return 'running'
}

export function isAbTestRunning(test: AbTest, now = Date.now()) {
  return test.variants.length > 1 && getAbTestStatus(test, now) === 'running'
}

/** The test id events report: `none` outside its window. */
export function getAbTestReportedId(test: AbTest, now = Date.now()) {
  return isAbTestRunning(test, now) ? test.id : 'none'
}

export function getAbTestControl(test: AbTest) {
  return test.variants[0].id
}

/** FNV-1a: a stable, evenly spread split that needs no server. */
function hashString(value: string) {
  let hash = 0x811c9dc5
  for (let index = 0; index < value.length; index++) {
    hash ^= value.charCodeAt(index)
    hash = Math.imul(hash, 0x01000193)
  }
  return hash >>> 0
}

/** The variant the hash gives `accountId` while the test runs. */
export function getAssignedVariant(test: AbTest, accountId: string) {
  const index = hashString(`${test.id}:${accountId}`) % test.variants.length
  return test.variants[index]?.id ?? getAbTestControl(test)
}

/** The variant this account gets now: a picked one, else the hash, else control. */
export function getAbTestVariant(
  test: AbTest,
  accountId: string | null | undefined,
  override = readAbTestOverride(test.id),
  now = Date.now(),
) {
  if (override && test.variants.some((variant) => variant.id === override)) {
    return override
  }
  if (!accountId || !isAbTestRunning(test, now)) return getAbTestControl(test)
  return getAssignedVariant(test, accountId)
}

// ---------- visitor tests ----------

/** Picks a variant at random: visitors have no id to hash. */
export function pickAbTestVariant(test: AbTest, random = Math.random) {
  const index = Math.floor(random() * test.variants.length)
  return test.variants[index]?.id ?? getAbTestControl(test)
}

/** The cookie that keeps a visitor's variant; it holds only the variant id. */
export function getAbTestCookieName(test: AbTest) {
  return `ab_${test.id}`
}

/** A day past the window, so a sign-up on the last day can still record it. */
export function getAbTestCookieExpiry(test: AbTest) {
  const end = test.endsAt ? Date.parse(test.endsAt) : Number.NaN
  return new Date(
    (Number.isFinite(end) ? end : Date.now()) + 24 * 60 * 60 * 1000,
  )
}

/** The variant a `Cookie` header keeps for `test`, if it names one of its variants. */
export function readAbTestCookie(
  test: AbTest,
  cookieHeader: string | null | undefined,
): string | null {
  if (!cookieHeader) return null
  const name = getAbTestCookieName(test)
  for (const part of cookieHeader.split(';')) {
    const separator = part.indexOf('=')
    if (separator < 0 || part.slice(0, separator).trim() !== name) continue
    const value = part.slice(separator + 1).trim()
    return test.variants.some((variant) => variant.id === value) ? value : null
  }
  return null
}

/**
 * Account prefs key holding the visitor tests an account signed up in: a JSON
 * object string of test id to variant id, as `{"home-hero-2026-12":"team"}`.
 */
export const AB_TESTS_PREFS_KEY = 'console.abTests'

/**
 * `stored` (the prefs value) with `picks` added, or `null` when it already
 * holds every pick. A test recorded once keeps its first variant.
 */
export function mergeAbTestPrefs(
  stored: unknown,
  picks: Record<string, string>,
): string | null {
  let recorded: Record<string, unknown> = {}
  if (typeof stored === 'string' && stored) {
    try {
      const parsed: unknown = JSON.parse(stored)
      if (parsed && typeof parsed === 'object' && !Array.isArray(parsed)) {
        recorded = parsed as Record<string, unknown>
      }
    } catch {
      recorded = {}
    }
  }
  const added = Object.entries(picks).filter(
    ([testId]) => !(testId in recorded),
  )
  if (added.length === 0) return null
  return JSON.stringify({ ...recorded, ...Object.fromEntries(added) })
}

// ---------- variants picked in Debug → A/B tests ----------

const OVERRIDES_KEY = 'debug:abTests'
const CHANGE_EVENT = 'appwrite:ab-tests-change'

function getStorage(): Storage | null {
  if (typeof window === 'undefined') return null
  try {
    return window.localStorage
  } catch {
    return null
  }
}

function readOverrides(): Record<string, string> {
  try {
    const parsed: unknown = JSON.parse(
      getStorage()?.getItem(OVERRIDES_KEY) ?? '{}',
    )
    return parsed && typeof parsed === 'object'
      ? (parsed as Record<string, string>)
      : {}
  } catch {
    return {}
  }
}

/** The variant picked for `testId` in this browser, if any. */
export function readAbTestOverride(testId: string): string | null {
  const value = readOverrides()[testId]
  return typeof value === 'string' ? value : null
}

/** Pick a variant for this browser, or `null` to go back to the assigned one. */
export function setAbTestOverride(testId: string, variant: string | null) {
  const storage = getStorage()
  if (!storage) return
  const overrides = readOverrides()
  if (variant) overrides[testId] = variant
  else delete overrides[testId]
  try {
    if (Object.keys(overrides).length === 0) storage.removeItem(OVERRIDES_KEY)
    else storage.setItem(OVERRIDES_KEY, JSON.stringify(overrides))
  } catch {
    return
  }
  window.dispatchEvent(new CustomEvent(CHANGE_EVENT))
}

function subscribe(listener: () => void) {
  const handleStorage = (event: StorageEvent) => {
    if (event.key === OVERRIDES_KEY) listener()
  }
  window.addEventListener(CHANGE_EVENT, listener)
  window.addEventListener('storage', handleStorage)
  return () => {
    window.removeEventListener(CHANGE_EVENT, listener)
    window.removeEventListener('storage', handleStorage)
  }
}

/** The variant picked for `testId`, updated when Debug → A/B tests changes it. */
export function useAbTestOverride(testId: string): string | null {
  return useSyncExternalStore(
    subscribe,
    () => readAbTestOverride(testId),
    () => null,
  )
}

/** The variant this account gets, following picks made in the debug menu. */
export function useAbTestVariant(
  test: AbTest,
  accountId: string | null | undefined,
) {
  const override = useAbTestOverride(test.id)
  return getAbTestVariant(test, accountId, override)
}

// ---------- exposure ----------

const EXPOSURE_KEY_PREFIX = 'analytics:experimentExposed:'

/**
 * Whether this browser session should report seeing `test`, once: only while
 * it runs, and never for a variant picked in the debug menu. Exposure is
 * counted once per session, so a report's people per variant are the ones
 * who could see it.
 */
export function claimAbTestExposure(test: AbTest, now = Date.now()) {
  if (typeof window === 'undefined') return false
  if (!isAbTestRunning(test, now) || readAbTestOverride(test.id)) return false
  const key = `${EXPOSURE_KEY_PREFIX}${test.id}`
  try {
    if (window.sessionStorage.getItem(key)) return false
    window.sessionStorage.setItem(key, '1')
  } catch {
    // Without storage every page load reports; visitors still count people.
  }
  return true
}

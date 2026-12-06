/**
 * A/B tests: every split the Console runs, in one list.
 *
 * Accounts are split by a hash of the test id and the account id, so a person
 * sees the same variant on every device and the reports can recompute who got
 * what. Outside a test's window everyone gets its control and events report
 * `none`.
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
}

/**
 * Which ways into the upgrade page a Free organization gets. Its scheduled
 * report recomputes each account's variant with the same hash in SQL, so
 * change `id` or the variants only together with it.
 */
export const UPGRADE_ENTRY_TEST: AbTest = {
  id: 'upgrade-entry-2026-12',
  name: 'Upgrade entry',
  description:
    'Free organizations whose members can see billing: the header Upgrade button, the plan usage column beside the projects list, or both.',
  variants: [
    { id: 'header', description: 'Header Upgrade button only, as before.' },
    {
      id: 'column',
      description: 'Plan usage column only; no header Upgrade button.',
    },
    { id: 'both', description: 'Header Upgrade button and usage column.' },
  ],
  startsAt: '2026-12-06T14:00:00Z',
  endsAt: '2026-12-20T14:00:00Z',
  report: 'upgrade-entry-experiment-report',
}

/** Every A/B test, running or not. Keep ended ones until their code is gone. */
export const AB_TESTS: readonly AbTest[] = [UPGRADE_ENTRY_TEST]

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

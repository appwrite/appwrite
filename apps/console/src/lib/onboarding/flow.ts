/**
 * Onboarding flow for new accounts (`/onboarding`): five steps between email
 * verification and the console. Progress and answers live in account prefs
 * (`console.onboarding`), so a reload or a later sign-in resumes the flow.
 */

import type { Models } from '@appwrite.io/console'
import { isConsoleImpersonationActive } from '@/lib/console-impersonation'
import {
  EMPTY_ONBOARDING_PREFS,
  parseOnboardingPrefs,
  type UserPrefs,
  type OnboardingPrefs,
} from '@/lib/user-prefs-keys'
import { isZeroAccount } from '@/lib/zero/session'
import type { OnboardingVariant } from '@/lib/onboarding/variant'

export const ONBOARDING_PATH = '/onboarding'

/** Projects the project step lists when the organization already has some. */
export const ONBOARDING_PROJECTS_LIMIT = 6

export const ONBOARDING_STEPS = [
  'community',
  'source',
  'role',
  'project',
  'connect',
] as const

export type OnboardingStepId = (typeof ONBOARDING_STEPS)[number]

export type OnboardingBuildPath = 'agent' | 'sdk'

/** Steps a person can skip; the rest need an answer to continue. */
export const ONBOARDING_OPTIONAL_STEPS: ReadonlySet<OnboardingStepId> = new Set(
  ['community', 'source'],
)

/**
 * Accounts created this recently open the flow on their first console visit.
 * Older accounts never see it, so turning the flag on leaves existing
 * customers alone.
 */
export const ONBOARDING_NEW_ACCOUNT_WINDOW_MS = 3 * 24 * 60 * 60 * 1000

export function isOnboardingStepId(value: unknown): value is OnboardingStepId {
  return (
    typeof value === 'string' &&
    (ONBOARDING_STEPS as readonly string[]).includes(value)
  )
}

export function isOnboardingBuildPath(
  value: unknown,
): value is OnboardingBuildPath {
  return value === 'agent' || value === 'sdk'
}

export function getOnboardingStepIndex(step: OnboardingStepId): number {
  return ONBOARDING_STEPS.indexOf(step)
}

export function getNextOnboardingStep(
  step: OnboardingStepId,
): OnboardingStepId | null {
  return ONBOARDING_STEPS[getOnboardingStepIndex(step) + 1] ?? null
}

export function getPreviousOnboardingStep(
  step: OnboardingStepId,
): OnboardingStepId | null {
  const index = getOnboardingStepIndex(step)
  return index > 0 ? ONBOARDING_STEPS[index - 1]! : null
}

/** The step to resume on, from saved progress. */
export function resolveOnboardingStep(
  prefs: OnboardingPrefs,
): OnboardingStepId {
  return isOnboardingStepId(prefs.step) ? prefs.step : ONBOARDING_STEPS[0]
}

export function isOnboardingFinished(prefs: OnboardingPrefs): boolean {
  return !!prefs.completedAt || !!prefs.dismissedAt
}

type OnboardingAccount = Pick<Models.User, '$createdAt'> & {
  prefs?: unknown
  labels?: string[]
  impersonatorUserId?: string | null
}

/**
 * Whether the console should open the onboarding flow for this account instead
 * of the organization overview: the sign-up flow is the onboarding in use, the
 * account is new (or has started the flow and not finished it), and nobody is
 * impersonating it.
 */
export function shouldOpenOnboarding(
  account: OnboardingAccount | null | undefined,
  variant: OnboardingVariant,
  now: number = Date.now(),
): boolean {
  if (variant !== 'signup' || !account) return false
  if (isConsoleImpersonationActive(account)) return false
  // The anonymous owner of a Zero project claims it through its own flow.
  if (isZeroAccount(account)) return false

  const prefs = parseOnboardingPrefs(account.prefs as UserPrefs | undefined)
  if (isOnboardingFinished(prefs)) return false
  if (prefs.startedAt) return true

  const createdAt = Date.parse(account.$createdAt)
  return (
    Number.isFinite(createdAt) &&
    now - createdAt <= ONBOARDING_NEW_ACCOUNT_WINDOW_MS
  )
}

/**
 * Whether `/onboarding` may render for this account: the sign-up flow is the
 * onboarding in use, and the flow is due to open or was started and not
 * finished (a debug replay on an older account).
 */
export function canViewOnboarding(
  account: OnboardingAccount | null | undefined,
  variant: OnboardingVariant,
  now: number = Date.now(),
): boolean {
  if (variant !== 'signup' || !account) return false
  if (shouldOpenOnboarding(account, variant, now)) return true
  if (isConsoleImpersonationActive(account) || isZeroAccount(account)) {
    return false
  }
  const prefs = parseOnboardingPrefs(account.prefs as UserPrefs | undefined)
  return !!prefs.startedAt && !isOnboardingFinished(prefs)
}

/** Fresh progress for an account entering the flow. */
export function startOnboardingPrefs(now: Date = new Date()): OnboardingPrefs {
  return {
    ...EMPTY_ONBOARDING_PREFS,
    startedAt: now.toISOString(),
    step: ONBOARDING_STEPS[0],
  }
}

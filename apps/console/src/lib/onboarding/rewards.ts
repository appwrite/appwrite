/**
 * Onboarding credits. Cloud grants each reward once per account and
 * organization (`POST /v1/account/rewards`) to verified accounts; a Free
 * organization holds them until a paid invoice, such as Pro's, spends them.
 *
 * Two groups, and an account earns from one (`ONBOARDING_CREDITS_TEST`):
 * the welcome step's community actions, or activation on the connect step,
 * which Cloud checks before it pays.
 */

import type { Models } from '@appwrite.io/console'
import {
  getAbTestReportedId,
  getAbTestVariant,
  ONBOARDING_CREDITS_TEST,
  useAbTestOverride,
} from '@/lib/ab-tests'
import type { OnboardingCommunityActionId } from '@/lib/onboarding/options'
import { formatDollars } from '@/lib/i18n/currency'

export type OnboardingCommunityRewardId = OnboardingCommunityActionId

/** `mcp`: a coding agent connected over MCP. `api`: a project's first API request. */
export type OnboardingActivationRewardId = 'mcp' | 'api'

export type OnboardingRewardId =
  | OnboardingCommunityRewardId
  | OnboardingActivationRewardId

export const ONBOARDING_REWARD_IDS: readonly OnboardingCommunityRewardId[] = [
  'github',
  'discord',
  'x',
  'linkedin',
  'youtube',
]

export const ONBOARDING_ACTIVATION_REWARD_IDS: readonly OnboardingActivationRewardId[] =
  ['mcp', 'api']

/** Every reward Cloud grants, both groups. */
export const ONBOARDING_ALL_REWARD_IDS: readonly OnboardingRewardId[] = [
  ...ONBOARDING_REWARD_IDS,
  ...ONBOARDING_ACTIVATION_REWARD_IDS,
]

/** Dollars per community reward, as Cloud grants them. */
export const ONBOARDING_REWARD_CREDITS = 2

export const ONBOARDING_REWARD_TOTAL =
  ONBOARDING_REWARD_CREDITS * ONBOARDING_REWARD_IDS.length

/** Dollars per activation reward, as Cloud grants them. */
export const ONBOARDING_ACTIVATION_REWARD_CREDITS = 5

export const ONBOARDING_ACTIVATION_REWARD_TOTAL =
  ONBOARDING_ACTIVATION_REWARD_CREDITS * ONBOARDING_ACTIVATION_REWARD_IDS.length

/** Credits as the Console writes them: `$5`. */
export function formatCredits(amount: number) {
  return formatDollars(amount)
}

/** Dollars a reward adds. */
export function getOnboardingRewardCredits(rewardId: OnboardingRewardId) {
  return isOnboardingActivationRewardId(rewardId)
    ? ONBOARDING_ACTIVATION_REWARD_CREDITS
    : ONBOARDING_REWARD_CREDITS
}

export type OnboardingCreditsVariant = 'community' | 'activation'

type CreditsAccount = { $id: string; $createdAt: string }

/**
 * Which credits the onboarding offers this account. The test splits accounts
 * created in its window, so a variant is decided at sign-up and kept after
 * the window closes; a variant picked in Debug → A/B tests applies to any
 * account.
 */
export function getOnboardingCreditsVariant(
  account: CreditsAccount | null | undefined,
  override?: string | null,
): OnboardingCreditsVariant {
  const createdAt = account ? Date.parse(account.$createdAt) : Number.NaN
  // Without a sign-up time there is no split: control, unless picked.
  const variant = getAbTestVariant(
    ONBOARDING_CREDITS_TEST,
    Number.isFinite(createdAt) ? account?.$id : null,
    override,
    createdAt,
  )
  return variant === 'activation' ? 'activation' : 'community'
}

/** `getOnboardingCreditsVariant`, following picks made in the debug menu. */
export function useOnboardingCreditsVariant(
  account: CreditsAccount | null | undefined,
): OnboardingCreditsVariant {
  const override = useAbTestOverride(ONBOARDING_CREDITS_TEST.id)
  return getOnboardingCreditsVariant(account, override)
}

/** The test id this account's events report: `none` outside the split. */
export function getOnboardingCreditsReportedId(
  account: CreditsAccount | null | undefined,
): string {
  const createdAt = account ? Date.parse(account.$createdAt) : Number.NaN
  return Number.isFinite(createdAt)
    ? getAbTestReportedId(ONBOARDING_CREDITS_TEST, createdAt)
    : 'none'
}

/** Cloud only grants rewards into organizations this new. */
export const ONBOARDING_REWARD_WINDOW_MS = 30 * 24 * 60 * 60 * 1000

/** Months a claimed credit stays spendable. */
export const ONBOARDING_REWARD_VALIDITY_MONTHS = 6

const COUPON_PREFIX = 'onboarding-'

/** The credit's `couponId` Cloud writes for a reward. */
export function getOnboardingRewardCouponId(rewardId: OnboardingRewardId) {
  return COUPON_PREFIX + rewardId
}

export function isOnboardingRewardId(
  value: unknown,
): value is OnboardingRewardId {
  return (
    typeof value === 'string' &&
    (ONBOARDING_ALL_REWARD_IDS as readonly string[]).includes(value)
  )
}

export function isOnboardingCommunityRewardId(
  value: unknown,
): value is OnboardingCommunityRewardId {
  return (
    typeof value === 'string' &&
    (ONBOARDING_REWARD_IDS as readonly string[]).includes(value)
  )
}

export function isOnboardingActivationRewardId(
  value: unknown,
): value is OnboardingActivationRewardId {
  return (
    typeof value === 'string' &&
    (ONBOARDING_ACTIVATION_REWARD_IDS as readonly string[]).includes(value)
  )
}

/** Rewards an organization's credits already hold. */
export function getClaimedOnboardingRewards(
  credits: Pick<Models.Credit, 'couponId'>[],
): OnboardingRewardId[] {
  const claimed: OnboardingRewardId[] = []
  for (const credit of credits) {
    if (!credit.couponId.startsWith(COUPON_PREFIX)) continue
    const rewardId = credit.couponId.slice(COUPON_PREFIX.length)
    if (isOnboardingRewardId(rewardId) && !claimed.includes(rewardId)) {
      claimed.push(rewardId)
    }
  }
  return claimed
}

/**
 * Whether Cloud would grant rewards here: a verified account, and an
 * organization created inside the window. Ownership is checked when claiming.
 */
export function isEligibleForOnboardingRewards(
  account: { emailVerification?: boolean } | null | undefined,
  organization: Pick<Models.Team, '$createdAt'> | null | undefined,
  now: number = Date.now(),
): boolean {
  if (!account || account.emailVerification !== true || !organization) {
    return false
  }
  const createdAt = Date.parse(organization.$createdAt)
  return (
    Number.isFinite(createdAt) && now - createdAt <= ONBOARDING_REWARD_WINDOW_MS
  )
}

/** Rewards the welcome step has earned: every community action completed. */
export function getEarnedOnboardingRewards(
  community: string[],
): OnboardingRewardId[] {
  const earned: OnboardingRewardId[] = []
  for (const id of community) {
    if (isOnboardingCommunityRewardId(id) && !earned.includes(id)) {
      earned.push(id)
    }
  }
  return earned
}

/** Activation rewards earned: a coding agent connected, a request received. */
export function getEarnedActivationRewards(activity: {
  agentConnected: boolean
  requestReceived: boolean
}): OnboardingActivationRewardId[] {
  const earned: OnboardingActivationRewardId[] = []
  if (activity.agentConnected) earned.push('mcp')
  if (activity.requestReceived) earned.push('api')
  return earned
}

/** Activation rewards still pending: offered, not in the organization yet. */
export function getPendingActivationRewards(
  claimed: readonly OnboardingRewardId[],
): OnboardingActivationRewardId[] {
  return ONBOARDING_ACTIVATION_REWARD_IDS.filter((id) => !claimed.includes(id))
}

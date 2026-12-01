/**
 * Credits for the welcome step's community actions. Cloud grants them once
 * per account and organization (`POST /v1/account/rewards`) to verified
 * accounts; a Free organization holds them until a paid invoice, such as
 * Pro's, spends them.
 */

import type { Models } from '@appwrite.io/console'
import type { OnboardingCommunityActionId } from '@/lib/onboarding/options'

export type OnboardingRewardId = OnboardingCommunityActionId

export const ONBOARDING_REWARD_IDS: readonly OnboardingRewardId[] = [
  'github',
  'discord',
  'x',
  'linkedin',
  'youtube',
]

/** Dollars per reward, as Cloud grants them. */
export const ONBOARDING_REWARD_CREDITS = 2

export const ONBOARDING_REWARD_TOTAL =
  ONBOARDING_REWARD_CREDITS * ONBOARDING_REWARD_IDS.length

/** Cloud only grants rewards into organizations this new. */
export const ONBOARDING_REWARD_WINDOW_MS = 30 * 24 * 60 * 60 * 1000

/** Months a claimed credit stays spendable. */
export const ONBOARDING_REWARD_VALIDITY_MONTHS = 12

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
    (ONBOARDING_REWARD_IDS as readonly string[]).includes(value)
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
    if (isOnboardingRewardId(id) && !earned.includes(id)) earned.push(id)
  }
  return earned
}

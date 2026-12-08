import { describe, expect, test } from 'bun:test'
import { ONBOARDING_COMMUNITY_ACTIONS } from '../../src/lib/onboarding/options'
import {
  getClaimedOnboardingRewards,
  getEarnedOnboardingRewards,
  getOnboardingRewardCouponId,
  isEligibleForOnboardingRewards,
  ONBOARDING_REWARD_WINDOW_MS,
  ONBOARDING_REWARD_IDS,
  ONBOARDING_REWARD_TOTAL,
} from '../../src/lib/onboarding/rewards'

const NOW = Date.parse('2026-11-27T12:00:00.000Z')

function organization(ageMs: number) {
  return { $createdAt: new Date(NOW - ageMs).toISOString() }
}

describe('onboarding rewards', () => {
  test('cover every community action, and not the verified email', () => {
    expect(ONBOARDING_REWARD_IDS).toEqual(
      ONBOARDING_COMMUNITY_ACTIONS.map((action) => action.id),
    )
    expect(ONBOARDING_REWARD_TOTAL).toBe(10)
  })

  test('map to the coupon ids Cloud writes', () => {
    expect(getOnboardingRewardCouponId('github')).toBe('onboarding-github')
  })

  test('read claimed rewards from organization credits', () => {
    expect(
      getClaimedOnboardingRewards([
        { couponId: 'onboarding-github' },
        { couponId: 'onboarding-email' },
        { couponId: 'onboarding-github' },
        { couponId: 'onboarding-facebook' },
        { couponId: 'WELCOME50' },
      ]),
    ).toEqual(['github'])
  })

  test('earn each completed community action once', () => {
    expect(getEarnedOnboardingRewards([])).toEqual([])
    expect(
      getEarnedOnboardingRewards(['discord', 'x', 'discord', 'email']),
    ).toEqual(['discord', 'x'])
  })

  test('are offered to verified accounts in organizations inside the window', () => {
    const verified = { emailVerification: true }
    expect(
      isEligibleForOnboardingRewards(verified, organization(60_000), NOW),
    ).toBe(true)
    expect(
      isEligibleForOnboardingRewards(
        verified,
        organization(ONBOARDING_REWARD_WINDOW_MS),
        NOW,
      ),
    ).toBe(true)
    expect(
      isEligibleForOnboardingRewards(
        verified,
        organization(ONBOARDING_REWARD_WINDOW_MS + 1),
        NOW,
      ),
    ).toBe(false)
    expect(
      isEligibleForOnboardingRewards(
        { emailVerification: false },
        organization(60_000),
        NOW,
      ),
    ).toBe(false)
    expect(
      isEligibleForOnboardingRewards(null, organization(60_000), NOW),
    ).toBe(false)
    expect(isEligibleForOnboardingRewards(verified, null, NOW)).toBe(false)
    expect(
      isEligibleForOnboardingRewards(
        verified,
        { $createdAt: 'not a date' },
        NOW,
      ),
    ).toBe(false)
  })
})

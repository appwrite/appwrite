import { describe, expect, test } from 'bun:test'
import { ONBOARDING_COMMUNITY_ACTIONS } from '../../src/lib/onboarding/options'
import { ONBOARDING_CREDITS_TEST } from '../../src/lib/ab-tests'
import {
  getClaimedOnboardingRewards,
  getEarnedActivationRewards,
  getEarnedOnboardingRewards,
  getOnboardingCreditsReportedId,
  getOnboardingCreditsVariant,
  getOnboardingRewardCouponId,
  getOnboardingRewardCredits,
  getPendingActivationRewards,
  isEligibleForOnboardingRewards,
  ONBOARDING_ACTIVATION_REWARD_TOTAL,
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
        { couponId: 'onboarding-api' },
        { couponId: 'WELCOME50' },
      ]),
    ).toEqual(['github', 'api'])
  })

  test('earn each completed community action once', () => {
    expect(getEarnedOnboardingRewards([])).toEqual([])
    expect(
      getEarnedOnboardingRewards(['discord', 'x', 'discord', 'email', 'mcp']),
    ).toEqual(['discord', 'x'])
  })

  test('pay activation $5 each, the same $10 at most as the community', () => {
    expect(getOnboardingRewardCredits('mcp')).toBe(5)
    expect(getOnboardingRewardCredits('api')).toBe(5)
    expect(getOnboardingRewardCredits('github')).toBe(2)
    expect(ONBOARDING_ACTIVATION_REWARD_TOTAL).toBe(ONBOARDING_REWARD_TOTAL)
  })

  test('earn activation for a connected agent and a received request', () => {
    expect(
      getEarnedActivationRewards({
        agentConnected: false,
        requestReceived: false,
      }),
    ).toEqual([])
    expect(
      getEarnedActivationRewards({
        agentConnected: true,
        requestReceived: false,
      }),
    ).toEqual(['mcp'])
    expect(
      getEarnedActivationRewards({
        agentConnected: true,
        requestReceived: true,
      }),
    ).toEqual(['mcp', 'api'])
  })

  test('keep activation rewards pending until the organization holds them', () => {
    expect(getPendingActivationRewards([])).toEqual(['mcp', 'api'])
    expect(getPendingActivationRewards(['github', 'mcp'])).toEqual(['api'])
    expect(getPendingActivationRewards(['api', 'mcp'])).toEqual([])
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

describe('onboarding credits test', () => {
  const start = Date.parse(ONBOARDING_CREDITS_TEST.startsAt!)
  const end = Date.parse(ONBOARDING_CREDITS_TEST.endsAt!)

  function account(index: number, createdAt: number) {
    return {
      $id: `user-${index}`,
      $createdAt: new Date(createdAt).toISOString(),
    }
  }

  test('runs 14 days with community as control', () => {
    expect(end - start).toBe(14 * 24 * 60 * 60 * 1000)
    expect(ONBOARDING_CREDITS_TEST.variants.map((v) => v.id)).toEqual([
      'community',
      'activation',
    ])
  })

  test('splits accounts created in the window about evenly', () => {
    const variants = Array.from({ length: 2_000 }, (_, index) =>
      getOnboardingCreditsVariant(account(index, start + 60_000), null),
    )
    const activation = variants.filter((v) => v === 'activation').length
    expect(activation).toBeGreaterThan(900)
    expect(activation).toBeLessThan(1_100)
  })

  test('decides by sign-up time, not by today', () => {
    // An account from the window keeps its variant whenever it is asked, so
    // some get activation even with today outside the window; accounts from
    // before or after it get control.
    const inside = Array.from({ length: 50 }, (_, index) =>
      getOnboardingCreditsVariant(account(index, end - 60_000), null),
    )
    expect(inside).toContain('activation')
    for (let index = 0; index < 50; index++) {
      expect(getOnboardingCreditsVariant(account(index, start - 1), null)).toBe(
        'community',
      )
      expect(getOnboardingCreditsVariant(account(index, end), null)).toBe(
        'community',
      )
    }
  })

  test('reports the test only for accounts created in the window', () => {
    expect(getOnboardingCreditsReportedId(account(1, start + 60_000))).toBe(
      ONBOARDING_CREDITS_TEST.id,
    )
    expect(getOnboardingCreditsReportedId(account(1, start - 1))).toBe('none')
    expect(getOnboardingCreditsReportedId(account(1, end))).toBe('none')
    expect(getOnboardingCreditsReportedId(null)).toBe('none')
  })

  test('a variant picked in the debug menu applies to any account', () => {
    expect(
      getOnboardingCreditsVariant(account(1, start - 1), 'activation'),
    ).toBe('activation')
    expect(getOnboardingCreditsVariant(null, 'activation')).toBe('activation')
    expect(
      getOnboardingCreditsVariant({ $id: 'user-1', $createdAt: 'nope' }, null),
    ).toBe('community')
  })
})

/**
 * `isSelfServiceProPlan` gates every in-console Enterprise prompt. A false
 * positive sends Free, Start, or self-hosted users to sales with support
 * questions; a false negative hides the prompts from the Pro orgs they target.
 */

import { describe, expect, test } from 'bun:test'
import {
  type CanonicalPlanId,
  getPlanNameFromTier,
  isMovingToFreePlan,
  isSelfServiceProPlan,
  resolveOrganizationPlanDisplayLabel,
} from '@/lib/utils/plan-filter'

/**
 * The org badge reads the plan id; the billing card reads the plan name. Both
 * must name the same plan.
 */
describe('getPlanNameFromTier', () => {
  test.each<[string, CanonicalPlanId]>([
    ['tier-0', 'free'],
    ['tier-1-1', 'start'],
    ['tier-1', 'pro'],
    ['tier-1-annual', 'pro'],
    ['tier-2', 'core'],
    ['auto-1', 'education'],
    ['official-tier-1', 'core'],
    ['official-tier-2', 'core'],
    ['enterprise', 'custom'],
  ] as const)('plan %s is %s', (planId, expected) => {
    expect(getPlanNameFromTier(planId)).toBe(expected)
  })
})

describe('resolveOrganizationPlanDisplayLabel', () => {
  test('names an official org Core before its plan record loads', () => {
    expect(
      resolveOrganizationPlanDisplayLabel({ billingPlan: 'official-tier-1' }),
    ).toBe('Core')
  })

  test('names annual Pro as Pro, before and after its plan record loads', () => {
    expect(
      resolveOrganizationPlanDisplayLabel({ billingPlan: 'tier-1-annual' }),
    ).toBe('Pro')
    expect(
      resolveOrganizationPlanDisplayLabel({
        billingPlan: 'tier-1-annual',
        planId: 'tier-1-annual',
        planName: 'Pro (annual)',
      }),
    ).toBe('Pro')
  })
})

/**
 * An organization moving to Free takes the account's free slot, and the
 * downgrade wizard offers to delete whichever organization holds it.
 */
describe('isMovingToFreePlan', () => {
  test.each([
    ['tier-0', true],
    ['tier-1', false],
    ['tier-1-1', false],
    ['', false],
    [null, false],
    [undefined, false],
  ])(
    'a scheduled change to %p returns %p',
    (billingPlanDowngrade, expected) => {
      expect(isMovingToFreePlan({ billingPlanDowngrade })).toBe(expected)
    },
  )
})

describe('isSelfServiceProPlan', () => {
  test.each([
    ['tier-1', true],
    ['tier-0', false],
    ['tier-1-1', false],
    ['tier-2', false],
    ['auto-1', false],
    ['enterprise', false],
  ])('plan %s returns %p', (planId, expected) => {
    expect(isSelfServiceProPlan({ $id: planId, selfService: true })).toBe(
      expected,
    )
  })

  test('treats a missing selfService flag as self-serve', () => {
    expect(isSelfServiceProPlan({ $id: 'tier-1' })).toBe(true)
  })

  test('excludes a Pro plan that is not self-serve', () => {
    expect(isSelfServiceProPlan({ $id: 'tier-1', selfService: false })).toBe(
      false,
    )
  })

  test('excludes the self-hosted plan', () => {
    expect(
      isSelfServiceProPlan({ $id: 'self-hosted', selfService: false }),
    ).toBe(false)
  })

  test('excludes a plan that has not loaded', () => {
    expect(isSelfServiceProPlan(undefined)).toBe(false)
    expect(isSelfServiceProPlan(null)).toBe(false)
  })
})

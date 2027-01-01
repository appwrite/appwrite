/**
 * Annual plans. Cloud sells an annual term as a plan of its own
 * (`tier-1-annual`, "Pro (annual)", and `tier-1-1-annual`, "Start (annual)")
 * whose price is for the whole year. To
 * people it is the same plan paid another way, so the Console shows one card
 * per plan with an Annual/Monthly toggle, and prices both by the month.
 */

import { BillingPlanTier } from '@/lib/constants/billing-plan'

export type BillingInterval = 'annual' | 'monthly'

/** What a plan is priced at until someone picks an interval. */
export const DEFAULT_BILLING_INTERVAL: BillingInterval = 'monthly'

export const PRO_ANNUAL_PLAN_ID = BillingPlanTier.Tier1Annual
export const START_ANNUAL_PLAN_ID = BillingPlanTier.StartAnnual

const ANNUAL_SUFFIX = '-annual'

export function isAnnualPlanId(planId: string | null | undefined): boolean {
  return !!planId && planId.trim().toLowerCase().endsWith(ANNUAL_SUFFIX)
}

export function getPlanInterval(
  planId: string | null | undefined,
): BillingInterval {
  return isAnnualPlanId(planId) ? 'annual' : 'monthly'
}

/** The same plan paid the other way: `tier-1` and `tier-1-annual`. */
export function getIntervalCounterpart(planId: string): string {
  return isAnnualPlanId(planId)
    ? planId.slice(0, -ANNUAL_SUFFIX.length)
    : `${planId}${ANNUAL_SUFFIX}`
}

/** Moving between the annual and the monthly price of one plan. */
export function isIntervalSwitch(
  fromPlanId: string | null | undefined,
  toPlanId: string | null | undefined,
): boolean {
  return !!fromPlanId && !!toPlanId
    ? getIntervalCounterpart(fromPlanId) === toPlanId
    : false
}

/** A catalogue price by the month: an annual plan's is for the year. */
export function getMonthlyPrice(
  planId: string | null | undefined,
  price: number,
): number {
  return isAnnualPlanId(planId) ? price / 12 : price
}

/** One entry per plan: a plan sold both ways is listed at `interval` only. */
export function pickPlansForInterval<T extends { id: string }>(
  plans: readonly T[],
  interval: BillingInterval,
): T[] {
  const ids = new Set(plans.map((plan) => plan.id))
  return plans.filter(
    (plan) =>
      !ids.has(getIntervalCounterpart(plan.id)) ||
      getPlanInterval(plan.id) === interval,
  )
}

/**
 * How much cheaper a year is than 12 monthly payments, in whole percent, for
 * the plans in `plans` that are sold both ways. One figure stands for all of
 * them, so it is the smallest, rounded down: it never promises more than a
 * price gives. 0 when there is nothing to compare, which includes two prices
 * in different currencies.
 */
export function getAnnualSavings(
  plans: readonly { id: string; price?: number | null; currency?: string }[],
): number {
  let savings = 0
  for (const annual of plans) {
    if (!isAnnualPlanId(annual.id)) continue
    const monthlyId = getIntervalCounterpart(annual.id)
    const monthly = plans.find((plan) => plan.id === monthlyId)
    if (monthly?.currency !== annual.currency) continue
    const year = (monthly?.price ?? 0) * 12
    const saved = year - (annual.price ?? 0)
    if (!annual.price || saved <= 0) continue
    const percent = Math.floor((saved * 100) / year)
    savings = savings === 0 ? percent : Math.min(savings, percent)
  }
  return savings
}

/** Whether any of `plans` is sold both ways, so a toggle has something to do. */
export function hasIntervalChoice(plans: readonly { id: string }[]): boolean {
  const ids = new Set(plans.map((plan) => plan.id))
  return plans.some((plan) => ids.has(getIntervalCounterpart(plan.id)))
}

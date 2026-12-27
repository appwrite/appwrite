import { describe, expect, test } from 'bun:test'
import {
  getAnnualSavings,
  getIntervalCounterpart,
  getMonthlyPrice,
  getPlanInterval,
  hasIntervalChoice,
  isIntervalSwitch,
  pickPlansForInterval,
  PRO_ANNUAL_PLAN_ID,
} from '@/lib/billing/annual-plans'
import { pricingFaqItems } from '@/lib/pricing/faq'
import {
  getPricingPlanPrice,
  PRO_ANNUAL_SAVINGS,
  pricingPlans,
} from '@/lib/pricing/plans'

const catalogue = [
  { id: 'tier-0' },
  { id: 'tier-1-1' },
  { id: 'tier-1' },
  { id: PRO_ANNUAL_PLAN_ID },
]

describe('annual plans', () => {
  test('a plan and its annual version point at each other', () => {
    expect(getIntervalCounterpart('tier-1')).toBe(PRO_ANNUAL_PLAN_ID)
    expect(getIntervalCounterpart(PRO_ANNUAL_PLAN_ID)).toBe('tier-1')
    expect(getPlanInterval('tier-1')).toBe('monthly')
    expect(getPlanInterval(PRO_ANNUAL_PLAN_ID)).toBe('annual')
    expect(getPlanInterval(null)).toBe('monthly')
  })

  test.each([
    ['tier-1', PRO_ANNUAL_PLAN_ID, true],
    [PRO_ANNUAL_PLAN_ID, 'tier-1', true],
    ['tier-1', 'tier-1', false],
    ['tier-1-1', PRO_ANNUAL_PLAN_ID, false],
    ['tier-0', PRO_ANNUAL_PLAN_ID, false],
    [PRO_ANNUAL_PLAN_ID, 'tier-0', false],
    [null, PRO_ANNUAL_PLAN_ID, false],
  ])('%p to %p is a billing switch: %p', (from, to, expected) => {
    expect(isIntervalSwitch(from, to)).toBe(expected)
  })

  test('prices a year by the month and leaves monthly plans alone', () => {
    expect(getMonthlyPrice(PRO_ANNUAL_PLAN_ID, 240)).toBe(20)
    expect(getMonthlyPrice('tier-1', 25)).toBe(25)
  })

  test.each([
    ['USD', 25, 240, 20],
    ['GBP', 20, 192, 20],
    ['EUR, rounded down', 23, 228, 17],
    ['no cheaper', 20, 240, 0],
    ['dearer', 19, 240, 0],
    ['free', 0, 0, 0],
  ])('saves whole percent over a year: %s', (_, month, year, expected) => {
    const plans = [
      { id: 'tier-0', price: 0 },
      { id: 'tier-1', price: month },
      { id: PRO_ANNUAL_PLAN_ID, price: year },
    ]
    expect(getAnnualSavings(plans)).toBe(expected)
    expect(getAnnualSavings(plans.slice(0, 2))).toBe(0)
    expect(getAnnualSavings(plans.slice(2))).toBe(0)
  })

  test('lists each plan once, at the chosen interval', () => {
    const ids = (interval: 'annual' | 'monthly') =>
      pickPlansForInterval(catalogue, interval).map((plan) => plan.id)
    expect(ids('annual')).toEqual(['tier-0', 'tier-1-1', PRO_ANNUAL_PLAN_ID])
    expect(ids('monthly')).toEqual(['tier-0', 'tier-1-1', 'tier-1'])
  })

  test('without an annual plan on sale nothing is dropped or offered', () => {
    const monthlyOnly = catalogue.filter(
      (plan) => plan.id !== PRO_ANNUAL_PLAN_ID,
    )
    expect(pickPlansForInterval(monthlyOnly, 'annual')).toEqual(monthlyOnly)
    expect(hasIntervalChoice(monthlyOnly)).toBe(false)
    expect(hasIntervalChoice(catalogue)).toBe(true)
  })
})

/** The pricing page is static, and says what a year saves next to these. */
describe('annual price on the pricing page', () => {
  const pro = pricingPlans.find((plan) => plan.id === 'pro')!
  const amount = (price: string) => Number(price.slice(1))

  test('the written answer agrees with the prices', () => {
    const answer = pricingFaqItems.find(
      (item) => item.question === 'How does annual billing work?',
    )?.answer
    expect(PRO_ANNUAL_SAVINGS).toBeGreaterThan(0)
    expect(answer).toContain(`saves ${PRO_ANNUAL_SAVINGS}%`)
    expect(answer).toContain(
      `${pro.annual!.total} instead of $${amount(pro.price) * 12}`,
    )
  })

  test('the monthly value is the year divided by twelve, in whole dollars', () => {
    expect(amount(pro.annual!.price) * 12).toBe(amount(pro.annual!.total))
    expect(Number.isInteger(amount(pro.annual!.price))).toBe(true)
  })

  test('plans without an annual price keep theirs', () => {
    const free = pricingPlans.find((plan) => plan.id === 'free')!
    expect(getPricingPlanPrice(free, 'annual')).toBe(free.price)
    expect(getPricingPlanPrice(pro, 'monthly')).toBe(pro.price)
    expect(getPricingPlanPrice(pro, 'annual')).toBe(pro.annual!.price)
  })
})

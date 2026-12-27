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
  getPricingPlanAnnualTotal,
  getPricingPlanPrice,
  getProAnnualSavings,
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

  test('never compares prices in different currencies', () => {
    expect(
      getAnnualSavings([
        { id: 'tier-1', price: 25, currency: 'USD' },
        { id: PRO_ANNUAL_PLAN_ID, price: 192, currency: 'GBP' },
      ]),
    ).toBe(0)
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
describe.each([
  ['USD', '$25', '$20', '$240', '$300', 20],
  ['GBP', '£20', '£16', '£192', '£240', 20],
  ['EUR', '€23', '€19', '€228', '€276', 17],
])(
  'annual price on the pricing page in %s',
  (currency, monthly, byTheMonth, total, twelveMonths, savings) => {
    const pro = pricingPlans.find((plan) => plan.id === 'pro')!

    test('a year is priced by the month, in whole amounts', () => {
      expect(getPricingPlanPrice(pro, 'monthly', currency)).toBe(monthly)
      expect(getPricingPlanPrice(pro, 'annual', currency)).toBe(byTheMonth)
      expect(getPricingPlanAnnualTotal(pro, currency)).toBe(total)
      expect(getProAnnualSavings(currency)).toBe(savings)
    })

    test('the written answer agrees with the prices', () => {
      const answer = pricingFaqItems.find(
        (item) => item.question === 'How does annual billing work?',
      )?.answer
      if (typeof answer !== 'function') throw new Error('No priced answer')
      expect(answer(currency, (text) => text)).toContain(
        `${total} instead of ${twelveMonths}, which saves ${savings}%.`,
      )
    })
  },
)

test('plans without an annual price keep theirs', () => {
  const free = pricingPlans.find((plan) => plan.id === 'free')!
  expect(getPricingPlanPrice(free, 'annual')).toBe('$0')
  expect(getPricingPlanAnnualTotal(free)).toBeUndefined()
})

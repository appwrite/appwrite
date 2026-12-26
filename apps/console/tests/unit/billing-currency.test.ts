import { describe, expect, test } from 'bun:test'
import {
  formatCurrency,
  getCurrencySymbol,
  getOrganizationCurrency,
} from '@/components/pages/organizations/$orgId/billing/utils'
import { getPricingPlanPrice, pricingPlans } from '@/lib/pricing/plans'
import type { PricingPlan } from '@/lib/pricing/types'
import { getPlanPriceIn, resolveBillingCurrency } from '@/lib/billing/currency'
import {
  BILLING_CURRENCY_TEST,
  getAbTestControl,
  getAbTestVariant,
  isAbTestRunning,
} from '@/lib/ab-tests'
import { formatDedicatedMonthlyPrice } from '@/lib/database-create-pricing'

describe('formatCurrency', () => {
  test('keeps USD output unchanged', () => {
    expect(formatCurrency(25)).toBe('$25.00')
    expect(formatCurrency(1234.5, 'USD')).toBe('$1,234.50')
    expect(formatCurrency(-3.2, 'USD')).toBe('-$3.20')
  })

  test('uses the code of the given currency', () => {
    expect(formatCurrency(20, 'GBP')).toBe('£20.00')
    expect(formatCurrency(20, 'EUR')).toBe('€20.00')
  })

  test('formats JPY without decimals', () => {
    expect(formatCurrency(2500, 'JPY')).toBe('¥2,500')
  })

  test('trims whole amounts only when asked', () => {
    expect(formatCurrency(25, 'USD', { trimWholeAmounts: true })).toBe('$25')
    expect(formatCurrency(0, 'USD', { trimWholeAmounts: true })).toBe('$0')
    expect(formatCurrency(24.5, 'USD', { trimWholeAmounts: true })).toBe(
      '$24.50',
    )
  })
})

describe('currency helpers', () => {
  test('symbol for input adornments', () => {
    expect(getCurrencySymbol('USD')).toBe('$')
    expect(getCurrencySymbol('GBP')).toBe('£')
  })

  test('organizations without a billing currency are billed in USD', () => {
    expect(getOrganizationCurrency({})).toBe('USD')
    expect(getOrganizationCurrency(null)).toBe('USD')
    expect(getOrganizationCurrency({ billingCurrency: 'GBP' })).toBe('GBP')
  })
})

describe('getPricingPlanPrice', () => {
  const pro = pricingPlans.find((plan) => plan.id === 'pro')!

  test('renders the pricing cards as before', () => {
    expect(pricingPlans.map((plan) => getPricingPlanPrice(plan))).toEqual([
      '$0',
      '$25',
      'Custom',
    ])
  })

  test('falls back to USD instead of converting', () => {
    expect(getPricingPlanPrice(pro, 'GBP')).toBe('$25')
  })

  test('uses a listed price in the requested currency', () => {
    const plan: PricingPlan = { ...pro, prices: { USD: 25, GBP: 20 } }
    expect(getPricingPlanPrice(plan, 'GBP')).toBe('£20')
  })
})

describe('getPlanPriceIn', () => {
  const pro = { price: 25, currency: 'USD', prices: { USD: 25, GBP: 20 } }

  test('USD plans read as before', () => {
    expect(getPlanPriceIn(pro, 'USD')).toEqual({ price: 25, currency: 'USD' })
  })

  test('uses the price listed in the chosen currency', () => {
    expect(getPlanPriceIn(pro, 'GBP')).toEqual({ price: 20, currency: 'GBP' })
  })

  test('falls back to USD, never converting', () => {
    expect(getPlanPriceIn(pro, 'EUR')).toEqual({ price: 25, currency: 'USD' })
  })

  test('servers without prices quote the plan currency', () => {
    expect(getPlanPriceIn({ price: 15 }, 'GBP')).toEqual({
      price: 15,
      currency: 'USD',
    })
    expect(getPlanPriceIn({ price: 20, currency: 'GBP' }, 'EUR')).toEqual({
      price: 20,
      currency: 'GBP',
    })
    expect(getPlanPriceIn(null, 'USD')).toEqual({ price: 0, currency: 'USD' })
  })
})

describe('resolveBillingCurrency', () => {
  test('offers the chosen currency until a paid invoice locks it', () => {
    expect(resolveBillingCurrency('GBP', null, false)).toBe('GBP')
    expect(resolveBillingCurrency('GBP', 'USD', false)).toBe('GBP')
    expect(resolveBillingCurrency('GBP', 'USD', true)).toBe('USD')
  })
})

describe('BILLING_CURRENCY_TEST', () => {
  test('everyone gets USD until the split is scheduled', () => {
    expect(getAbTestControl(BILLING_CURRENCY_TEST)).toBe('USD')
    expect(isAbTestRunning(BILLING_CURRENCY_TEST)).toBe(false)
    expect(getAbTestVariant(BILLING_CURRENCY_TEST, 'user-1', null)).toBe('USD')
  })

  test('a variant picked in the debug menu applies', () => {
    expect(getAbTestVariant(BILLING_CURRENCY_TEST, 'user-1', 'GBP')).toBe('GBP')
  })
})

describe('formatDedicatedMonthlyPrice', () => {
  test('keeps USD output unchanged', () => {
    expect(formatDedicatedMonthlyPrice(10)).toBe('$10/mo')
    expect(formatDedicatedMonthlyPrice(1200.5)).toBe('$1200.50/mo')
  })

  test('takes the plan currency symbol', () => {
    expect(formatDedicatedMonthlyPrice(8, getCurrencySymbol('GBP'))).toBe(
      '£8/mo',
    )
  })
})

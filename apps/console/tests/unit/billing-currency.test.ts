import { describe, expect, test } from 'bun:test'
import {
  formatCurrency,
  getCurrencySymbol,
  getOrganizationCurrency,
} from '@/components/pages/organizations/$orgId/billing/utils'
import { getPricingPlanPrice, pricingPlans } from '@/lib/pricing/plans'
import type { PricingPlan } from '@/lib/pricing/types'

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

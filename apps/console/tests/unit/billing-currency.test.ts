import { describe, expect, test } from 'bun:test'
import type { Models } from '@appwrite.io/console'
import {
  formatCurrency,
  getCurrencySymbol,
  getOrganizationCurrency,
} from '@/components/pages/organizations/$orgId/billing/utils'
import { getPricingPlanPrice, pricingPlans } from '@/lib/pricing/plans'
import type { PricingPlan } from '@/lib/pricing/types'
import { getCountryCurrency, getPlanPriceIn } from '@/lib/billing/currency'
import { getMarketingFaqScript } from '@/lib/marketing/route-meta'
import { comparisonTables } from '@/lib/pricing/comparison-data'
import {
  DATABASE_PRICING_COMPARISON_ROWS,
  DEDICATED_DATABASE_PRICING_TIERS,
} from '@/lib/pricing/dedicated-databases'
import {
  formatListPrice,
  formatPricedText,
  isPricedText,
  priced,
} from '@/lib/pricing/priced-text'
import {
  DATABASE_COMPUTE_CREDITS_NOTE,
  formatDedicatedAddonPrice,
  formatDedicatedMonthlyPrice,
} from '@/lib/database-create-pricing'
import { mapDedicatedDatabaseSpecifications } from '@/lib/database-specs'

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
    const plan: PricingPlan = { ...pro, prices: { USD: 25 } }
    expect(getPricingPlanPrice(plan, 'monthly', 'GBP')).toBe('$25')
    expect(getPricingPlanPrice(pro, 'monthly', 'JPY')).toBe('$25')
  })

  test('uses a listed price in the requested currency', () => {
    expect(getPricingPlanPrice(pro, 'monthly', 'GBP')).toBe('£20')
    expect(getPricingPlanPrice(pro, 'monthly', 'EUR')).toBe('€23')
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

/** The server's `app/config/locale/eu.json`, which decides a locale's `eu`. */
const EU_COUNTRIES =
  'AT BE HR BG CY CZ DK EE FI FR DE GR HU IE IT LV LT LU MT NL PL PT RO SK SI ES SE'

describe('getCountryCurrency', () => {
  test.each([
    ['GB', 'GBP'],
    ['gb', 'GBP'],
    ['DE', 'EUR'],
    ['IE', 'EUR'],
    // Joined the euro area in 2023 and 2026.
    ['HR', 'EUR'],
    ['BG', 'EUR'],
    // Uses the euro outside the EU.
    ['ME', 'EUR'],
    // In Europe, outside the EU.
    ['CH', 'USD'],
    ['NO', 'USD'],
    ['US', 'USD'],
    ['IN', 'USD'],
    [null, 'USD'],
  ])('%p pays in %p', (country, currency) => {
    expect(getCountryCurrency(country)).toBe(currency)
  })

  test.each(EU_COUNTRIES.split(' '))(
    '%p is in the EU and pays in euros',
    (country) => {
      expect(getCountryCurrency(country)).toBe('EUR')
    },
  )
})

describe('list prices in copy', () => {
  test('keep cents where there are any, and go below a cent', () => {
    const prices = { USD: 2.8, GBP: 2.19, EUR: 0.004 }
    expect(formatListPrice(prices)).toBe('$2.80')
    expect(formatListPrice(prices, 'GBP')).toBe('£2.19')
    expect(formatListPrice(prices, 'EUR')).toBe('€0.004')
    expect(formatListPrice({ USD: 1699, GBP: 1331 }, 'GBP')).toBe('£1,331')
  })

  test('are filled in after translation', () => {
    const cell = priced('From {price}/mo', { USD: 10, EUR: 9 })
    expect(formatPricedText(cell)).toBe('From $10/mo')
    expect(
      formatPricedText(cell, 'EUR', (text) =>
        text.replace('From {price}/mo', '{price}/月から'),
      ),
    ).toBe('€9/月から')
    expect(formatPricedText('Custom', 'EUR')).toBe('Custom')
  })

  test('structured data quotes dollars', () => {
    const script = getMarketingFaqScript([
      {
        question: 'How much?',
        answer: priced('From {price}/mo', { USD: 10, GBP: 8 }),
      },
    ])
    expect(script.children).toContain('From $10/mo')
  })

  test('the pricing page quotes one currency', () => {
    const quoted = [
      DATABASE_COMPUTE_CREDITS_NOTE,
      ...comparisonTables.flatMap((table) =>
        table.rows.flatMap((row) => [
          row.info,
          row.free,
          row.pro,
          row.enterprise,
        ]),
      ),
      ...DATABASE_PRICING_COMPARISON_ROWS.flatMap((row) => [
        row.serverless,
        row.dedicated,
      ]),
      ...DEDICATED_DATABASE_PRICING_TIERS.map((tier) => tier.price),
    ].filter(isPricedText)
    const inDollarsOnly = quoted
      .filter((value) => formatPricedText(value, 'GBP').includes('$'))
      .map((value) => value.text)

    expect(quoted.length).toBeGreaterThan(30)
    // Cloud has no pound or euro price for extra users.
    expect(inDollarsOnly).toEqual(['{price} per 1,000 users'])
  })
})

describe('formatDedicatedMonthlyPrice', () => {
  test('keeps USD output unchanged', () => {
    expect(formatDedicatedMonthlyPrice(10, 'USD')).toBe('$10/mo')
    expect(formatDedicatedMonthlyPrice(1200.5, 'USD')).toBe('$1200.50/mo')
    expect(formatDedicatedAddonPrice(9.8, 'USD')).toBe('+$9.80/mo')
    expect(formatDedicatedAddonPrice(0, 'USD')).toBe('$0/mo')
  })

  test('uses the given currency', () => {
    expect(formatDedicatedMonthlyPrice(8, 'GBP')).toBe('£8/mo')
    expect(formatDedicatedAddonPrice(9.2, 'EUR')).toBe('+€9.20/mo')
    expect(formatDedicatedAddonPrice(0, 'EUR')).toBe('€0/mo')
  })
})

describe('mapDedicatedDatabaseSpecifications', () => {
  const specification = {
    slug: 's-2vcpu-4gb',
    name: 'Standard Plus',
    price: 38,
    storageOverageRate: 0.098,
    bandwidthOverageRate: 0.06,
    replicaRate: 1,
    pitrRate: 0.2,
    cpu: 2000,
    memory: 4096,
    maxConnections: 300,
    includedStorage: 50,
    includedBandwidth: 400,
    enabled: true,
  }

  test('prices a specification in the currency Cloud names', () => {
    const named = { ...specification, currency: 'GBP' }

    expect(mapDedicatedDatabaseSpecifications([named])[0]).toMatchObject({
      price: '£38/mo',
      monthlyPrice: 38,
      currency: 'GBP',
    })
  })

  test('reads dollars from a server that names no currency', () => {
    expect(
      mapDedicatedDatabaseSpecifications([
        {
          ...specification,
          price: 49,
        } as Models.DedicatedDatabaseSpecification,
      ])[0],
    ).toMatchObject({ price: '$49/mo', monthlyPrice: 49, currency: 'USD' })
  })
})

/**
 * The currency plans are shown and billed in. It follows the visitor's
 * country: pounds in the United Kingdom, euros in the EU and wherever else the
 * euro is the currency, dollars everywhere else. An EU country moves to its own
 * currency once Cloud has prices in it. The Console sends the currency on every
 * organization create and plan change; Cloud never derives it, and refuses
 * one the plan is not priced in or the organization can no longer move to.
 */

export const DEFAULT_BILLING_CURRENCY = 'USD'

/** ISO 3166-1 alpha-2 countries and territories that pay in euros. */
const EURO_COUNTRIES: ReadonlySet<string> = new Set([
  // Euro area
  'AT',
  'BE',
  'BG',
  'CY',
  'DE',
  'EE',
  'ES',
  'FI',
  'FR',
  'GR',
  'HR',
  'IE',
  'IT',
  'LT',
  'LU',
  'LV',
  'MT',
  'NL',
  'PT',
  'SI',
  'SK',
  // In the EU with a currency Cloud has no prices in
  'CZ',
  'DK',
  'HU',
  'PL',
  'RO',
  'SE',
  // Outside the EU, using the euro
  'AD',
  'MC',
  'ME',
  'SM',
  'VA',
  'XK',
  // Territories of euro area countries with a code of their own
  'AX',
  'BL',
  'GF',
  'GP',
  'MF',
  'MQ',
  'PM',
  'RE',
  'YT',
])

/** Amounts by currency code. A currency missing here has no price of its own. */
export type CurrencyPrices = Readonly<Partial<Record<string, number>>>

export function getCountryCurrency(
  countryCode: string | null | undefined,
): string {
  const country = countryCode?.trim().toUpperCase()
  if (country === 'GB') return 'GBP'
  if (country && EURO_COUNTRIES.has(country)) return 'EUR'
  return DEFAULT_BILLING_CURRENCY
}

type PricedPlan = {
  price?: number
  currency?: string
  /** Price by currency code; Cloud only offers a plan in the currencies listed. */
  prices?: unknown
}

/**
 * A plan's price in `currency`, or in USD when the plan has no price in it.
 * Prices are never converted between currencies.
 */
export function getPlanPriceIn(
  plan: PricedPlan | null | undefined,
  currency: string,
): { price: number; currency: string } {
  const prices =
    plan?.prices && typeof plan.prices === 'object'
      ? (plan.prices as Record<string, unknown>)
      : {}
  const listed = prices[currency]
  if (typeof listed === 'number') return { price: listed, currency }
  const usd = prices[DEFAULT_BILLING_CURRENCY]
  if (typeof usd === 'number') {
    return { price: usd, currency: DEFAULT_BILLING_CURRENCY }
  }
  // Servers before multi-currency send one price, in the plan's currency.
  return {
    price: plan?.price ?? 0,
    currency: plan?.currency || DEFAULT_BILLING_CURRENCY,
  }
}

/** The currency a plan's amounts are in; the pinned Console SDK does not type it yet. */
export function getBillingPlanCurrency(plan: object | null | undefined) {
  return (plan as PricedPlan | null)?.currency || DEFAULT_BILLING_CURRENCY
}

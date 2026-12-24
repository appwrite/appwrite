/**
 * The currency the upgrade flow prices and bills in. The Console chooses it
 * (`BILLING_CURRENCY_TEST`, USD outside a split) and sends it on every
 * organization create and plan change; Cloud refuses one the plan is not
 * priced in, or one that differs from an organization's after its first paid
 * invoice.
 */

export const DEFAULT_BILLING_CURRENCY = 'USD'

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

/**
 * The currency to price and bill in: the organization's once a paid invoice
 * locks it, else the offered one.
 */
export function resolveBillingCurrency(
  offered: string,
  organizationCurrency: string | null,
  locked: boolean,
): string {
  return locked && organizationCurrency ? organizationCurrency : offered
}

/** The currency a plan's amounts are in; the pinned Console SDK does not type it yet. */
export function getBillingPlanCurrency(plan: object | null | undefined) {
  return (plan as PricedPlan | null)?.currency || DEFAULT_BILLING_CURRENCY
}

import { SALES_FORM_ROUTE } from '@/lib/sales/contact-sales'
import { DATABASE_COMPUTE_CREDITS_NOTE } from '@/lib/database-create-pricing'
import {
  getAnnualSavings,
  getIntervalCounterpart,
  type BillingInterval,
} from '@/lib/billing/annual-plans'
import {
  DEFAULT_BILLING_CURRENCY,
  getPlanPriceIn,
} from '@/lib/billing/currency'
import { formatCurrency } from '@/components/pages/organizations/$orgId/billing/utils'
import type { PricingPlan } from './types'

/**
 * Plan cards on /pricing. Most visitors never scroll past them, so each card
 * lists the limits buyers actually hit or pay for (database reads, extra
 * projects, storage) and leaves the rest to the comparison table. One short
 * fact per bullet, so each fits on one line. Keep every value in step with
 * the cloud repo's app/config/plans.php.
 */
export const pricingPlans: readonly PricingPlan[] = [
  {
    id: 'free',
    name: 'Free',
    prices: { USD: 0, GBP: 0, EUR: 0 },
    description: 'A great fit for passion projects and small applications.',
    features: [
      'Unlimited API requests',
      '2 projects',
      '1 TablesDB per project',
      '1 bucket per project',
      '2 functions per project',
      'Unlimited hosted sites',
      '75K monthly active users',
      '500K database reads',
      '250K database writes',
      '2GB storage',
      '5GB bandwidth',
      '750K executions',
      '1 member',
      'Community support',
    ],
    footnote:
      'Usage limits are shared across your projects. Projects pause after 1 week of inactivity.',
    cta: 'Start project',
    ctaVariant: 'outline',
    href: '/sign-up',
    internal: true,
  },
  {
    id: 'pro',
    name: 'Pro',
    prices: { USD: 25, GBP: 20, EUR: 23 },
    pricePrefix: 'From',
    priceSuffix: '/month',
    annualPrices: { USD: 240, GBP: 192, EUR: 228 },
    description:
      'For production applications that scale with included resources and pay as you go.',
    callout: DATABASE_COMPUTE_CREDITS_NOTE,
    features: [
      'No project pausing',
      'Unlimited databases, buckets, and functions',
      'TablesDB, DocumentsDB, and VectorsDB',
      'PostgreSQL and MySQL',
      'Dedicated database compute',
      'Unlimited members and roles',
      '200K monthly active users',
      '1.75M database reads',
      '750K database writes',
      '150GB storage',
      '2TB bandwidth',
      '3.5M executions',
      '3 environments per project',
      'Daily backups',
      'Custom SMTP',
      'Pay as you go with budget caps',
      'Email support',
    ],
    footnote:
      'Included usage is per project. SSO and HIPAA BAA are available as add-ons.',
    cta: 'Start project',
    ctaVariant: 'brandCta',
    href: '/sign-up',
    internal: true,
    popular: true,
  },
  {
    id: 'enterprise',
    name: 'Enterprise',
    price: 'Custom',
    description:
      'For enterprises that need more power, premium support, and advanced security features.',
    features: [
      'Uptime SLAs',
      '24/7 private Slack channel',
      'Success manager',
      'Single Sign-On (SSO)',
      'Custom organization roles',
      'SOC-2, HIPAA, and BAA',
      'Activity logs',
      'Log drains',
      '90-day log retention',
      'Custom backup policies',
      'Advanced self-hosting',
    ],
    cta: 'Contact us',
    ctaVariant: 'outline',
    href: SALES_FORM_ROUTE,
    internal: true,
  },
]

type PlanPrices = Pick<PricingPlan, 'price' | 'prices' | 'annualPrices'>

/**
 * The price by the month a card shows, in `currency` or in USD when the plan
 * has no price in it. Plans not sold by the year keep their monthly price.
 */
export function getPricingPlanPrice(
  plan: PlanPrices,
  interval: BillingInterval = 'monthly',
  currency: string = DEFAULT_BILLING_CURRENCY,
): string {
  if (!plan.prices) return plan.price ?? ''
  const annual = interval === 'annual' ? plan.annualPrices : undefined
  const listed = getPlanPriceIn({ prices: annual ?? plan.prices }, currency)
  return formatCurrency(
    annual ? listed.price / 12 : listed.price,
    listed.currency,
    { trimWholeAmounts: true },
  )
}

/** What a year paid at once costs; undefined when the plan is not sold by the year. */
export function getPricingPlanAnnualTotal(
  plan: PlanPrices,
  currency: string = DEFAULT_BILLING_CURRENCY,
): string | undefined {
  if (!plan.annualPrices) return undefined
  const { price, currency: listed } = getPlanPriceIn(
    { prices: plan.annualPrices },
    currency,
  )
  return formatCurrency(price, listed, { trimWholeAmounts: true })
}

/** Percent `plans` save over 12 monthly payments. It differs by currency. */
export function getPricingAnnualSavings(
  plans: readonly PricingPlan[],
  currency: string = DEFAULT_BILLING_CURRENCY,
): number {
  return getAnnualSavings(
    plans
      .filter((plan) => plan.annualPrices)
      .flatMap((plan) => [
        { id: plan.id, ...getPlanPriceIn({ prices: plan.prices }, currency) },
        {
          id: getIntervalCounterpart(plan.id),
          ...getPlanPriceIn({ prices: plan.annualPrices }, currency),
        },
      ]),
  )
}

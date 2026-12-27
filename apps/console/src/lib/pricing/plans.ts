import { SALES_FORM_ROUTE } from '@/lib/sales/contact-sales'
import { DATABASE_COMPUTE_CREDITS_NOTE } from '@/lib/database-create-pricing'
import {
  getAnnualSavings,
  PRO_ANNUAL_PLAN_ID,
  type BillingInterval,
} from '@/lib/billing/annual-plans'
import { BillingPlanTier } from '@/lib/constants/billing-plan'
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
    price: '$0',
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
    price: '$25',
    pricePrefix: 'From',
    priceSuffix: '/month',
    annual: { price: '$20', total: '$240' },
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

const pro = pricingPlans.find((plan) => plan.id === 'pro')

/** Percent an annual Pro saves over 12 monthly payments. */
export const PRO_ANNUAL_SAVINGS = getAnnualSavings([
  { id: BillingPlanTier.Tier1, price: Number(pro?.price.slice(1)) },
  { id: PRO_ANNUAL_PLAN_ID, price: Number(pro?.annual?.total.slice(1)) },
])

/** The price a card shows at `interval`; plans without an annual price keep theirs. */
export function getPricingPlanPrice(
  plan: Pick<PricingPlan, 'price' | 'annual'>,
  interval: BillingInterval,
): string {
  return interval === 'annual' && plan.annual ? plan.annual.price : plan.price
}

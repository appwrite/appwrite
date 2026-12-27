'use client'

import { useRef } from 'react'
import { Link } from '@tanstack/react-router'
import { ContactSalesLink } from '@/components/global/shared/ContactSalesLink'
import { MarketingSiteLink } from '@/components/global/shared/MarketingSiteLink'
import { Button } from '@/components/ui/button'
import {
  analyticsAttrs,
  type AnalyticsActionId,
} from '@/lib/analytics-actions'
import { useT } from '@/lib/i18n/translate'
import { SALES_FORM_ROUTE } from '@/lib/sales/contact-sales'
import { cn } from '@/lib/utils'
import { DEFAULT_BILLING_INTERVAL } from '@/lib/billing/annual-plans'
import { getPricingPlanPrice, pricingPlans } from '@/lib/pricing/plans'
import { startPricingPlan } from '@/lib/pricing/start-plan'
import type { PricingPlan } from '@/lib/pricing/types'
import { useIntersectionVisible } from '@/hooks/use-intersection-visible'
import { useMarketingIdleReady } from '@/hooks/use-marketing-idle-ready'
import { useStartPlanVisibility } from '@/hooks/use-start-plan-visibility'
import { usePricingCurrency } from '@/hooks/use-visitor-currency'
import {
  getProPlanBadgeLabel,
  getPricingPlanCardsContainerClassName,
  pricingCompactCardsReserveClassName,
  PricingPlanBillingNote,
  PricingPlanCardsShell,
} from '@/components/pages/pricing/_components/PricingShared'

type PricingTier = {
  id: string
  name: string
  plan: PricingPlan
  priceSuffix?: string
  description: string
  cta: string
  ctaVariant: 'brandCta' | 'outline'
  href: string
  contactSales?: boolean
  marketingAware?: boolean
  popular?: boolean
}

const HOME_PRICING_CTA_ACTIONS: Record<string, AnalyticsActionId> = {
  free: 'home-pricing-start-free',
  start: 'home-pricing-start-start',
  pro: 'home-pricing-start-pro',
  enterprise: 'home-pricing-contact-enterprise',
}

const [freePlan, proPlan, enterprisePlan] = pricingPlans

const pricingTiers: PricingTier[] = [
  {
    id: 'free',
    name: 'Free',
    plan: freePlan,
    description: 'A great fit for passion projects and small applications.',
    cta: 'Start project',
    ctaVariant: 'outline',
    href: '/sign-up',
  },
  {
    id: 'pro',
    name: 'Pro',
    plan: proPlan,
    priceSuffix: '/month',
    description:
      'For production applications that scale with included resources and pay as you go.',
    cta: 'Start project',
    ctaVariant: 'brandCta',
    href: '/sign-up',
    popular: true,
  },
  {
    id: 'enterprise',
    name: 'Enterprise',
    plan: enterprisePlan,
    description: 'For enterprises that need more power and premium support.',
    cta: 'Contact us',
    ctaVariant: 'outline',
    href: SALES_FORM_ROUTE,
    contactSales: true,
  },
]

const outlineTierButtonClassName =
  'border-[var(--brand-cta)]/30 text-foreground hover:bg-[var(--brand-cta)]/10 hover:text-foreground'

function PricingTierCta({ tier }: { tier: PricingTier }) {
  const t = useT()
  const buttonClassName = cn(
    'h-10 w-full text-[13px]',
    tier.ctaVariant === 'outline' && outlineTierButtonClassName,
  )
  const action = HOME_PRICING_CTA_ACTIONS[tier.id]
  const analytics = action ? analyticsAttrs(action) : undefined

  if (tier.contactSales) {
    return (
      <Button variant={tier.ctaVariant} className={buttonClassName} asChild>
        <ContactSalesLink {...analytics}>
          {t(tier.cta)}
        </ContactSalesLink>
      </Button>
    )
  }

  if (tier.marketingAware) {
    return (
      <Button variant={tier.ctaVariant} className={buttonClassName} asChild>
        <MarketingSiteLink href={tier.href} {...analytics}>
          {t(tier.cta)}
        </MarketingSiteLink>
      </Button>
    )
  }

  return (
    <Button variant={tier.ctaVariant} className={buttonClassName} asChild>
      <Link to={tier.href} search={{ redirect: '/' }} {...analytics}>
        {t(tier.cta)}
      </Link>
    </Button>
  )
}

function PricingTierCard({
  tier,
  currency,
  columnCount,
  fourPlanGrid,
}: {
  tier: PricingTier
  currency: string
  columnCount: number
  fourPlanGrid: boolean
}) {
  const t = useT()
  const badgeLabel =
    tier.popular || tier.id === 'pro'
      ? getProPlanBadgeLabel(fourPlanGrid)
      : undefined
  return (
    <article
      className={cn(
        'group relative flex min-h-[280px] flex-col border-b border-border p-6 transition-colors duration-300 last:border-b-0 hover:bg-accent/15 sm:min-h-[300px] sm:border-e sm:border-b-0 sm:p-7',
        columnCount === 4
          ? 'sm:[&:nth-child(2n)]:border-e-0 lg:[&:nth-child(2n)]:border-e lg:[&:nth-child(4n)]:border-e-0'
          : 'sm:[&:nth-child(3n)]:border-e-0',
        tier.popular &&
          'bg-[linear-gradient(to_bottom,color-mix(in_srgb,var(--brand-cta)_6%,transparent),transparent_60%)]',
      )}
    >
      {tier.popular ? (
        <div
          className="pointer-events-none absolute inset-x-0 top-0 h-px bg-gradient-to-r from-transparent via-[var(--brand-cta)] to-transparent opacity-70"
          aria-hidden
        />
      ) : null}
      <div className="flex flex-1 flex-col gap-4">
        <div className="flex flex-wrap items-center gap-2">
          <h3 className="text-[14px] font-semibold text-foreground">{t(tier.name)}</h3>
          {badgeLabel ? (
            <span className="rounded-full bg-[var(--brand-cta)]/10 px-2 py-0.5 text-[10px] font-medium text-[var(--brand-cta)]">
              {t(badgeLabel)}
            </span>
          ) : null}
        </div>

        <div>
          <p className="flex flex-wrap items-baseline gap-x-1.5">
            <span className="font-aeonik-pro text-[40px] font-normal leading-none tabular-nums tracking-tight text-foreground sm:text-[44px]">
              {t(
                getPricingPlanPrice(
                  tier.plan,
                  DEFAULT_BILLING_INTERVAL,
                  currency,
                ),
              )}
            </span>
            {tier.priceSuffix ? (
              <span className="text-[14px] text-muted-foreground">{t(tier.priceSuffix)}</span>
            ) : null}
          </p>
          <PricingPlanBillingNote
            plan={tier.plan}
            interval={DEFAULT_BILLING_INTERVAL}
            currency={currency}
            className="mt-2"
          />
        </div>

        <p className="text-[13px] leading-5 text-muted-foreground">{t(tier.description)}</p>
      </div>

      <div className="mt-8">
        <PricingTierCta tier={tier} />
      </div>
    </article>
  )
}

export function PricingSection() {
  const t = useT()
  const sectionRef = useRef<HTMLElement>(null)
  const { isVisible } = useIntersectionVisible(sectionRef, {
    rootMargin: '600px 0px',
    once: true,
  })
  const idleReady = useMarketingIdleReady(isVisible)
  const { ready, showStartPlan } = useStartPlanVisibility({
    enabled: idleReady,
  })
  const { currency } = usePricingCurrency({ enabled: idleReady })
  const startHomeTier: PricingTier = {
    id: startPricingPlan.id,
    name: startPricingPlan.name,
    plan: startPricingPlan,
    priceSuffix: startPricingPlan.priceSuffix,
    description: startPricingPlan.description,
    cta: startPricingPlan.cta,
    ctaVariant: startPricingPlan.ctaVariant,
    href: startPricingPlan.href,
  }
  const tiers = showStartPlan
    ? [pricingTiers[0], startHomeTier, ...pricingTiers.slice(1)]
    : pricingTiers

  return (
    <section ref={sectionRef} className="border-t border-border bg-background py-16 sm:py-20">
      <div
        className={getPricingPlanCardsContainerClassName(
          ready,
          showStartPlan,
        )}
      >
        <div className="flex flex-col gap-6 lg:flex-row lg:items-end lg:justify-between lg:gap-10">
          <h2 className="font-aeonik-pro max-w-xl text-balance text-[36px] font-normal leading-none tracking-tight text-foreground sm:text-[44px]">
            {t('Start building like a team of hundreds today')}
            <span aria-hidden="true" className="heading-cursor" />
          </h2>

          <div className="flex shrink-0 flex-wrap items-center gap-2">
            <Button variant="brandCta" className="h-10 text-[13px]" asChild>
              <Link
                to="/sign-up"
                search={{ redirect: '/' }}
                {...analyticsAttrs('home-start-building')}
              >
                {t('Start building')}
              </Link>
            </Button>
            <Button variant="outline" className="h-10 text-[13px]" asChild>
              <MarketingSiteLink
                href="/pricing"
                {...analyticsAttrs('home-view-pricing')}
              >
                {t('View pricing plans')}
              </MarketingSiteLink>
            </Button>
          </div>
        </div>

        <PricingPlanCardsShell
          ready={ready}
          reserveClassName={pricingCompactCardsReserveClassName}
          className="mt-10"
        >
          <div
            className={cn(
              'grid overflow-hidden rounded-xl border border-border bg-card/45',
              showStartPlan ? 'sm:grid-cols-2 lg:grid-cols-4' : 'sm:grid-cols-3',
            )}
          >
            {tiers.map((tier) => (
              <PricingTierCard
                key={tier.id}
                tier={tier}
                currency={currency}
                columnCount={tiers.length}
                fourPlanGrid={showStartPlan}
              />
            ))}
          </div>
        </PricingPlanCardsShell>
      </div>
    </section>
  )
}

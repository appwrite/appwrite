import { Check } from 'lucide-react'
import { Badge } from '@/components/ui/badge'
import { Button } from '@/components/ui/button'
import {
  BillingIntervalToggle,
  BillingNote,
} from '@/components/global/shared/BillingIntervalToggle'
import { ContactSalesLink } from '@/components/global/shared/ContactSalesLink'
import { MarketingSiteLink } from '@/components/global/shared/MarketingSiteLink'
import { ExternalLink } from '@/lib/icons'
import {
  analyticsAttrs,
  getUpgradePlanSelectAnalyticsAction,
} from '@/lib/analytics-actions'
import {
  getAnnualSavings,
  getMonthlyPrice,
  hasIntervalChoice,
  isAnnualPlanId,
  pickPlansForInterval,
  type BillingInterval,
} from '@/lib/billing/annual-plans'
import { useT } from '@/lib/i18n/translate'
import { cn } from '@/lib/utils'
import { formatCurrency } from '@/components/pages/organizations/$orgId/billing/utils'
import type { PricingPlan } from '@/lib/pricing/types'
import { getPricingPlanPrice, pricingPlans } from '@/lib/pricing/plans'
import { formatPricedText } from '@/lib/pricing/priced-text'

/** One plan the organization can move to, with its pricing card copy. */
export type PlanCardOption = {
  /** Catalogue key (`tier-1`). */
  id: string
  name: string
  /** Catalogue price: for the year on an annual plan, else for the month. */
  price: number
  currency: string
  /** The pricing page card for this plan, when it has one. */
  card?: PricingPlan
  description?: string
  /** What picking it means for this organization. */
  action: 'current' | 'upgrade' | 'downgrade' | 'create'
  /** The organization's own plan, paid the other way. */
  intervalSwitch: boolean
  /** Why it cannot be picked, if it cannot. */
  disabledReason?: string
}

const enterpriseCard = pricingPlans.find((plan) => plan.id === 'enterprise')

const COLUMN_CLASS =
  'flex flex-col gap-5 p-6 lg:row-span-5 lg:grid lg:grid-rows-subgrid lg:gap-y-5'

/**
 * Step one of the checkout: every plan side by side, with the copy and the
 * limits of the pricing page, so the plan is chosen before any payment field
 * shows. A plan sold by the month and by the year is one card, priced at
 * `interval`.
 */
export function PlanCards({
  plans: allPlans,
  interval,
  onIntervalChange,
  recommendedCard,
  recommendedLabel,
  orgId,
  onSelect,
}: {
  plans: PlanCardOption[]
  interval: BillingInterval
  onIntervalChange: (interval: BillingInterval) => void
  /** Pricing card of the plan to recommend. */
  recommendedCard: PricingPlan['id']
  recommendedLabel: string
  orgId?: string
  onSelect: (planId: string) => void
}) {
  const t = useT()
  const plans = pickPlansForInterval(allPlans, interval)
  const columns = plans.length + (enterpriseCard ? 1 : 0)

  return (
    <div className="space-y-4">
      {hasIntervalChoice(allPlans) ? (
        <BillingIntervalToggle
          value={interval}
          onValueChange={onIntervalChange}
          savings={getAnnualSavings(allPlans)}
          surface="upgrade"
          className="mx-auto mb-6"
        />
      ) : null}
      <div
        className={cn(
          'grid overflow-hidden rounded-xl border border-border bg-card/50',
          'divide-y divide-border lg:divide-x lg:divide-y-0',
          columns >= 4 ? 'lg:grid-cols-4' : 'lg:grid-cols-3',
        )}
      >
        {plans.map((plan) => (
          <PlanColumn
            key={plan.id}
            plan={plan}
            badge={
              plan.action === 'current' || plan.intervalSwitch
                ? { label: t('Current plan'), variant: 'info' }
                : plan.card?.id === recommendedCard
                  ? { label: t(recommendedLabel), variant: 'success' }
                  : null
            }
            onSelect={() => onSelect(plan.id)}
          />
        ))}
        {enterpriseCard ? (
          <EnterpriseColumn card={enterpriseCard} orgId={orgId} />
        ) : null}
      </div>

      <div className="flex justify-center">
        <Button
          variant="ghost"
          size="sm"
          className="h-8 text-[13px] text-muted-foreground"
          asChild
        >
          <MarketingSiteLink
            href="/pricing#compare"
            {...analyticsAttrs('upgrade-view-pricing')}
          >
            {t('Compare all features')}
            <ExternalLink className="ms-1.5 h-3.5 w-3.5" />
          </MarketingSiteLink>
        </Button>
      </div>
    </div>
  )
}

function PlanColumn({
  plan,
  badge,
  onSelect,
}: {
  plan: PlanCardOption
  badge: { label: string; variant: 'info' | 'success' } | null
  onSelect: () => void
}) {
  const t = useT()
  const card = plan.card
  const isCurrent = plan.action === 'current'
  const annual = isAnnualPlanId(plan.id)
  const analytics = getUpgradePlanSelectAnalyticsAction(plan.id)
  const note = card?.callout ?? card?.footnote
  const trailingNote = card?.callout ? card.footnote : undefined

  const ctaLabel =
    plan.action === 'current'
      ? t('Current plan')
      : plan.intervalSwitch
        ? annual
          ? t('Switch to annual')
          : t('Switch to monthly')
        : plan.action === 'downgrade'
          ? t('Downgrade to {plan}').replace('{plan}', plan.name)
          : plan.action === 'create'
            ? plan.price > 0
              ? t('Continue with {plan}').replace('{plan}', plan.name)
              : t('Create free organization')
            : t('Upgrade to {plan}').replace('{plan}', plan.name)

  return (
    <section
      className={cn(COLUMN_CLASS, isCurrent && 'bg-muted/30')}
      aria-label={plan.name}
      data-plan={plan.id}
    >
      <header className="space-y-2">
        <div className="flex min-h-5 items-center justify-between gap-2">
          <h2 className="text-[15px] font-semibold text-foreground">
            {plan.name}
          </h2>
          {badge ? (
            <Badge
              variant={badge.variant}
              className="h-5 shrink-0 px-2 py-0.5 text-[10px] font-medium"
            >
              {badge.label}
            </Badge>
          ) : null}
        </div>
        <p className="text-[13px] leading-5 text-muted-foreground">
          {card ? t(card.description) : plan.description}
        </p>
      </header>

      <PlanPrice
        prefix={card?.pricePrefix}
        price={formatCurrency(
          getMonthlyPrice(plan.id, plan.price),
          plan.currency,
          { trimWholeAmounts: true },
        )}
        suffix={t('/month')}
        annualTotal={
          annual
            ? formatCurrency(plan.price, plan.currency, {
                trimWholeAmounts: true,
              })
            : undefined
        }
        paid={plan.price > 0}
      />

      <div className="space-y-2">
        <Button
          className="h-9 w-full text-[13px]"
          variant={
            plan.action === 'upgrade' ||
            (plan.action === 'create' && plan.price > 0)
              ? 'brandCta'
              : 'outline'
          }
          disabled={isCurrent || !!plan.disabledReason}
          onClick={onSelect}
          {...(analytics ? analyticsAttrs(analytics) : {})}
        >
          {ctaLabel}
        </Button>
        {plan.disabledReason ? (
          <p className="text-[12px] leading-5 text-muted-foreground">
            {plan.disabledReason}
          </p>
        ) : null}
      </div>

      {note ? (
        <PlanNote>{formatPricedText(note, plan.currency, t)}</PlanNote>
      ) : (
        <div aria-hidden />
      )}

      <FeatureList features={card?.features ?? []} trailingNote={trailingNote} />
    </section>
  )
}

function EnterpriseColumn({
  card,
  orgId,
}: {
  card: PricingPlan
  orgId?: string
}) {
  const t = useT()
  return (
    <section
      className={COLUMN_CLASS}
      aria-label={card.name}
      data-plan="enterprise"
    >
      <header className="space-y-2">
        <div className="flex min-h-5 items-center">
          <h2 className="text-[15px] font-semibold text-foreground">
            {t(card.name)}
          </h2>
        </div>
        <p className="text-[13px] leading-5 text-muted-foreground">
          {t(card.description)}
        </p>
      </header>

      <PlanPrice price={t(getPricingPlanPrice(card))} />

      <div>
        <Button variant="outline" className="h-9 w-full text-[13px]" asChild>
          <ContactSalesLink source="plan-picker" orgId={orgId}>
            {t('Contact sales')}
          </ContactSalesLink>
        </Button>
      </div>

      <div aria-hidden />

      <FeatureList features={card.features} />
    </section>
  )
}

function PlanPrice({
  prefix,
  price,
  suffix,
  annualTotal,
  paid = false,
}: {
  prefix?: string
  price: string
  suffix?: string
  annualTotal?: string
  paid?: boolean
}) {
  const t = useT()
  return (
    <div className="flex flex-col justify-end gap-1">
      <span className="min-h-[1.125rem] text-[12px] text-muted-foreground">
        {prefix ? t(prefix) : null}
      </span>
      <p className="flex items-baseline gap-x-1.5">
        <span className="font-aeonik-pro text-[36px] leading-none tabular-nums tracking-tight text-foreground">
          {price}
        </span>
        {suffix ? (
          <span className="text-[13px] text-muted-foreground">{suffix}</span>
        ) : null}
      </p>
      <BillingNote annualTotal={annualTotal} paid={paid} className="mt-1" />
    </div>
  )
}

function PlanNote({ children }: { children: React.ReactNode }) {
  return (
    <p className="self-start rounded-lg border border-border bg-muted/30 px-3 py-2.5 text-[12px] leading-5 text-foreground/90">
      {children}
    </p>
  )
}

function FeatureList({
  features,
  trailingNote,
}: {
  features: readonly string[]
  trailingNote?: string
}) {
  const t = useT()
  return (
    <div className="flex flex-col gap-4 border-t border-border pt-5">
      <ul className="space-y-2.5">
        {features.map((feature) => (
          <li
            key={feature}
            className="flex items-start gap-2.5 text-[13px] leading-5 text-muted-foreground"
          >
            <Check
              className="mt-0.5 size-3.5 shrink-0 text-[var(--brand-cta)]"
              aria-hidden
            />
            <span>{t(feature)}</span>
          </li>
        ))}
      </ul>
      {trailingNote ? (
        <p className="text-[12px] leading-5 text-muted-foreground/80">
          {t(trailingNote)}
        </p>
      ) : null}
    </div>
  )
}

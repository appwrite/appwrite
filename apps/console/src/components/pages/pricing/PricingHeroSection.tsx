'use client'

import { HomeSoftLights } from '@/components/pages/home/HomeSoftLights'
import { BillingIntervalToggle } from '@/components/global/shared/BillingIntervalToggle'
import type { BillingInterval } from '@/lib/billing/annual-plans'
import { useT } from '@/lib/i18n/translate'
import { getProAnnualSavings } from '@/lib/pricing/plans'
import { useStartPlanVisibility } from '@/hooks/use-start-plan-visibility'
import { cn } from '@/lib/utils'
import {
  PricingCardsGrid,
  getPricingPlanCardsContainerClassName,
  pricingHeroThreePlansContainerClassName,
} from './_components/PricingShared'
import { PricingAiActions } from './_components/PricingAiActions'
import { PricingSectionHeading } from './_components/PricingSectionHeading'
import { PricingServicesAvatars } from './_components/PricingServicesAvatars'

export function PricingHeroSection({
  interval,
  onIntervalChange,
  currency,
}: {
  interval: BillingInterval
  onIntervalChange: (interval: BillingInterval) => void
  currency: string
}) {
  const t = useT()
  const { ready, showStartPlan } = useStartPlanVisibility()
  return (
    <section className="relative isolate overflow-hidden border-b border-border bg-background pb-14 pt-10 sm:pb-16 sm:pt-14 lg:pb-20">
      <HomeSoftLights variant="pricing" />
      <div className="relative z-[1] mx-auto w-full max-w-7xl px-4 sm:px-6">
        <PricingSectionHeading
          as="h1"
          className="lg:max-w-5xl"
          title={
            <>
              {t('Everything your app needs,')}
              {/* One line where it fits, split after the comma below that. */}
              <br className="lg:hidden" /> {t('one subscription')}
            </>
          }
          description={t(
            'Build, deploy, secure, and observe your app from one platform, all under one subscription.',
          )}
        />
        <PricingAiActions />
        <BillingIntervalToggle
          value={interval}
          onValueChange={onIntervalChange}
          savings={getProAnnualSavings(currency)}
          surface="pricing"
          className="mx-auto mt-8 sm:mt-10"
        />
      </div>

      <div
        className={cn(
          'relative z-[1] mt-8 sm:mt-10',
          getPricingPlanCardsContainerClassName(
            ready,
            showStartPlan,
            pricingHeroThreePlansContainerClassName,
          ),
        )}
      >
        <PricingCardsGrid interval={interval} currency={currency} />
      </div>

      <div className="relative z-[1] mx-auto w-full max-w-7xl px-4 sm:px-6">
        <PricingServicesAvatars />
      </div>
    </section>
  )
}

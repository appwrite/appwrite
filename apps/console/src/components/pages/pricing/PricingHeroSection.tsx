'use client'

import { HomeSoftLights } from '@/components/pages/home/HomeSoftLights'
import { BillingIntervalToggle } from '@/components/global/shared/BillingIntervalToggle'
import type { BillingInterval } from '@/lib/billing/annual-plans'
import { useT } from '@/lib/i18n/translate'
import { getPricingAnnualSavings } from '@/lib/pricing/plans'
import { getVisiblePricingPlans } from '@/lib/pricing/start-plan'
import { useVisitorPricing } from '@/hooks/use-visitor-pricing'
import { PricingCardsGrid } from './_components/PricingShared'
import { PricingAiActions } from './_components/PricingAiActions'
import { PricingSectionHeading } from './_components/PricingSectionHeading'
import { PricingServicesAvatars } from './_components/PricingServicesAvatars'

export function PricingHeroSection({
  interval,
  onIntervalChange,
}: {
  interval: BillingInterval
  onIntervalChange: (interval: BillingInterval) => void
}) {
  const t = useT()
  const { ready, showStartPlan, currency } = useVisitorPricing()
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
          savings={getPricingAnnualSavings(
            getVisiblePricingPlans(showStartPlan),
            currency,
          )}
          savingsReady={ready}
          surface="pricing"
          className="mx-auto mt-8 sm:mt-10"
        />
      </div>

      <div className="relative z-[1] mt-8 sm:mt-10">
        <PricingCardsGrid interval={interval} />
      </div>

      <div className="relative z-[1] mx-auto w-full max-w-7xl px-4 sm:px-6">
        <PricingServicesAvatars />
      </div>
    </section>
  )
}

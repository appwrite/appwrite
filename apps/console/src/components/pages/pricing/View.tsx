import { useState } from 'react'
import {
  DEFAULT_BILLING_INTERVAL,
  type BillingInterval,
} from '@/lib/billing/annual-plans'
import { ComparePlansSection } from './ComparePlansSection'
import { DatabasePricingSection } from './DatabasePricingSection'
import { FaqSection } from './FaqSection'
import { PricingCtaSection } from './PricingCtaSection'
import { PricingHashScroll } from './PricingHashScroll'
import { PricingHeroSection } from './PricingHeroSection'

export function View() {
  // One interval for the page: the closing cards follow the hero's toggle.
  const [interval, setInterval] = useState<BillingInterval>(
    DEFAULT_BILLING_INTERVAL,
  )
  return (
    <div className="min-w-0">
      <PricingHeroSection interval={interval} onIntervalChange={setInterval} />
      <DatabasePricingSection />
      <ComparePlansSection />
      <FaqSection />
      <PricingCtaSection interval={interval} />
      <PricingHashScroll />
    </div>
  )
}

import { useState } from 'react'
import {
  isPricingPlanGridReady,
  shouldShowStartPlan,
} from '@/lib/pricing/visitor-country-resolution'
import {
  useVisitorCountryCode,
  useVisitorCountryResolutionComplete,
} from '@/hooks/use-visitor-country'
import { getCountryCurrency } from '@/lib/billing/currency'

/**
 * What the visitor's country decides about prices: whether Start is sold there,
 * and the currency. Both come from one answer, so a page waits once and shows
 * plans and prices together. Until `ready` it is the server's answer: no Start
 * plan, in dollars.
 *
 * The last answer holds while the country is looked up again, so plans and
 * prices never switch back and forth.
 */
export function useVisitorPricing(options?: { enabled?: boolean }): {
  ready: boolean
  countryCode: string | null
  showStartPlan: boolean
  currency: string
} {
  const country = useVisitorCountryCode(options)
  const resolutionComplete = useVisitorCountryResolutionComplete(options)
  const resolved = isPricingPlanGridReady(country, resolutionComplete)
  /** `undefined` until the first answer; `null` when the country is unknown. */
  const [known, setKnown] = useState(resolved ? country : undefined)
  if (resolved && country !== known) setKnown(country)

  const ready = known !== undefined
  const countryCode = known ?? null
  return {
    ready,
    countryCode,
    showStartPlan: shouldShowStartPlan(ready, countryCode),
    currency: getCountryCurrency(countryCode),
  }
}

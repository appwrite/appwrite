import { useMemo } from 'react'
import { useVisitorPricing } from '@/hooks/use-visitor-pricing'
import { filterBillingPlansByLocation } from '@/lib/pricing/start-plan'
import { useBillingPlans } from '@/lib/react-query/hooks'

/**
 * Billing plans a visitor can choose, with country-gated Start plan regions
 * resolved the same way everywhere plans are sold. `currentPlanRef` keeps the
 * organization's current plan visible even outside its countries.
 */
export function useSelectableBillingPlans(currentPlanRef?: string | null) {
  const { plans: billingPlans, isLoading: billingPlansLoading } =
    useBillingPlans()
  const { ready: visitorCountryReady, countryCode: visitorCountryCode } =
    useVisitorPricing()

  const selectablePlans = useMemo(
    () =>
      filterBillingPlansByLocation(
        billingPlans,
        visitorCountryCode,
        currentPlanRef,
      ),
    [billingPlans, visitorCountryCode, currentPlanRef],
  )

  return {
    billingPlans,
    selectablePlans,
    isLoading: billingPlansLoading || !visitorCountryReady,
  }
}

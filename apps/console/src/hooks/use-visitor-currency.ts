import { useState } from 'react'
import { getCountryCurrency } from '@/lib/billing/currency'
import {
  useVisitorCountryCode,
  useVisitorCountryResolutionComplete,
} from '@/hooks/use-visitor-country'

type VisitorCurrencyOptions = { enabled?: boolean }

/**
 * The currency of the visitor's country. A failed country lookup runs again
 * on every mount and reads as unknown meanwhile, so the last country found
 * holds: prices must not flip to dollars and back.
 */
export function useVisitorCurrency(options?: VisitorCurrencyOptions): string {
  const country = useVisitorCountryCode(options)
  const [known, setKnown] = useState(country)
  if (country && country !== known) setKnown(country)
  return getCountryCurrency(country ?? known)
}

/**
 * The currency for public pages that are rendered before the country is
 * known: dollars, as on the server, until `ready`.
 */
export function usePricingCurrency(options?: VisitorCurrencyOptions): {
  ready: boolean
  currency: string
} {
  const currency = useVisitorCurrency(options)
  const complete = useVisitorCountryResolutionComplete(options)
  const [ready, setReady] = useState(false)
  if (complete && !ready) setReady(true)
  return { ready, currency: ready ? currency : getCountryCurrency(null) }
}

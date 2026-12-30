import { useEffect, useState, useSyncExternalStore } from 'react'
import { useQuery } from '@tanstack/react-query'
import {
  readMockLocaleCountryOverride,
  subscribeToDebugOverrides,
} from '@/lib/debug-overrides'
import {
  readMockLocaleCountryCookie,
  readSsrVisitorCountryFromWindow,
  readStoredVisitorCountry,
  readVisitorCountryCookie,
  subscribeStoredVisitorCountry,
} from '@/lib/locale/visitor-country'
import {
  localeQueryOptions,
  visitorCountryQueryOptions,
} from '@/lib/react-query/hooks/locale'
import { usePrefetchedLocale } from '@/lib/locale/prefetch-locale'
import {
  isVisitorCountryResolutionComplete,
  mergeVisitorCountryCode,
} from '@/lib/pricing/visitor-country-resolution'
import { getSsrVisitorCountry } from '@/lib/ssr-visitor-country'

export function readRequestVisitorCountry(): string | null {
  if (typeof window === 'undefined') {
    return getSsrVisitorCountry()
  }
  return (
    readMockLocaleCountryCookie() ??
    readVisitorCountryCookie() ??
    readSsrVisitorCountryFromWindow()
  )
}

function useMockVisitorCountry(): string | null {
  const [mockCountry, setMockCountry] = useState<string | null>(() =>
    readMockLocaleCountryCookie(),
  )

  useEffect(() => {
    const sync = () => {
      const next =
        readMockLocaleCountryOverride() ?? readMockLocaleCountryCookie()
      setMockCountry((prev) => (prev === next ? prev : next))
    }
    sync()
    const unsubStore = subscribeStoredVisitorCountry(sync)
    const unsubDebug = subscribeToDebugOverrides(sync)
    return () => {
      unsubStore()
      unsubDebug()
    }
  }, [])

  return mockCountry
}

const subscribeNever = () => () => undefined

/**
 * False on SSR and while hydrating so we never mismatch the empty grid. A screen
 * opened later starts true, so a country already known shows in its first paint.
 */
function useIsHydrated(): boolean {
  return useSyncExternalStore(
    subscribeNever,
    () => true,
    () => false,
  )
}

type VisitorCountryQueryOptions = {
  enabled?: boolean
}

function useVisitorCountryQueries(options?: VisitorCountryQueryOptions) {
  const queryEnabled = options?.enabled ?? true
  const localeQuery = useQuery({
    ...localeQueryOptions(),
    enabled: queryEnabled && typeof window !== 'undefined',
  })
  const localeFailed =
    localeQuery.isError && !localeQuery.isFetching && !localeQuery.isSuccess
  const visitorQuery = useQuery({
    ...visitorCountryQueryOptions(),
    enabled: queryEnabled && typeof window !== 'undefined' && localeFailed,
  })

  return { localeQuery, visitorQuery, localeFailed }
}

/**
 * Visitor country used for location-gated plans. locale.get() wins over CDN/cookie
 * geo so Indian VPN visitors are not stuck on a stale Cloudflare country.
 *
 * CDN/cookie geo is applied only after locale.get() has failed, so we never paint
 * the 3-plan grid from Cloudflare and then swap to the Indian 4-plan grid.
 */
export function useVisitorCountryCode(
  options?: VisitorCountryQueryOptions,
): string | null {
  const [allowDomStorage, setAllowDomStorage] = useState(false)
  const { localeQuery, visitorQuery, localeFailed } =
    useVisitorCountryQueries(options)
  const mockCountry = useMockVisitorCountry()
  const prefetchedLocale = usePrefetchedLocale()

  useEffect(() => {
    if (!localeFailed) return
    setAllowDomStorage(true)
  }, [localeFailed])

  const visitorCountry =
    typeof visitorQuery.data === 'string' ? visitorQuery.data : null

  return mergeVisitorCountryCode({
    mockCountry,
    localeCountry:
      localeQuery.isSuccess
        ? localeQuery.data?.countryCode
        : prefetchedLocale?.countryCode,
    visitorQueryCountry: localeFailed ? visitorCountry : null,
    requestCountry: localeFailed ? readRequestVisitorCountry() : null,
    storedCountry:
      localeFailed && allowDomStorage ? readStoredVisitorCountry() : null,
  })
}

export function useVisitorCountryQueryState(
  options?: VisitorCountryQueryOptions,
) {
  const { localeQuery, visitorQuery } = useVisitorCountryQueries(options)
  const prefetchedLocale = usePrefetchedLocale()

  return {
    visitorFetched: visitorQuery.isFetched,
    visitorError: visitorQuery.isError,
    visitorFetching: visitorQuery.isFetching,
    localeSuccess: localeQuery.isSuccess || !!prefetchedLocale,
    localeError: localeQuery.isError,
    localeFetching: localeQuery.isFetching && !prefetchedLocale,
  }
}

export function useVisitorCountryResolutionComplete(
  options?: VisitorCountryQueryOptions,
): boolean {
  const hydrated = useIsHydrated()
  const countryCode = useVisitorCountryCode(options)
  const requestCountry = readRequestVisitorCountry()
  const queries = useVisitorCountryQueryState(options)
  const mockCountry = useMockVisitorCountry()

  if (!hydrated) return false

  return isVisitorCountryResolutionComplete(countryCode, requestCountry, {
    ...queries,
    mockCountry,
  })
}

/** @deprecated Prefer useVisitorCountryResolutionComplete (requires both queries). */
export function useVisitorCountryQuerySettled(): boolean {
  return useVisitorCountryResolutionComplete()
}

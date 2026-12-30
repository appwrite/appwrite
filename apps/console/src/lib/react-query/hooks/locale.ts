/**
 * React Query hooks for Locale
 *
 * Handles locale code, countries, and locale information fetching.
 */

import { useMemo } from 'react'
import { queryOptions, useQuery, type QueryClient } from '@tanstack/react-query'
import type { Models } from '@appwrite.io/console'
import { getApiEndpoint } from '@/lib/appwrite/endpoint'
import { buildCountryLookups } from '@/lib/locale/country-lookups'
import {
  persistVisitorCountryCode,
  readMockLocaleCountryCookie,
} from '@/lib/locale/visitor-country'
import { readPrefetchedLocale } from '@/lib/locale/prefetch-locale'
import { normalizeCountryCode } from '@/lib/pricing/start-plan'
import { LONG_STALE_TIME } from './constants'

export const VISITOR_COUNTRY_QUERY_KEY = ['visitor-country'] as const

// ============================================================================
// QUERY FUNCTIONS
// ============================================================================

/**
 * Query function to fetch locale codes
 *
 * Uses the console SDK locale service to get all available locale codes.
 * @returns Locale codes from the API
 */
export async function fetchLocaleCodes() {
  const { sdk } = await import('@/lib/appwrite/sdk')
  const response = await sdk.forConsole.locale.listCodes()
  return response
}

/**
 * Query function to fetch countries
 *
 * Uses the console SDK locale service to get all available countries.
 * @returns Countries list from the API
 */
export async function fetchCountries() {
  const { sdk } = await import('@/lib/appwrite/sdk')
  const response = await sdk.forConsole.locale.listCountries()
  return response
}

/**
 * Query function to fetch continents
 *
 * Uses the console SDK locale service to get all available continents.
 * @returns Continents list from the API
 */
export async function fetchContinents() {
  const { sdk } = await import('@/lib/appwrite/sdk')
  const response = await sdk.forConsole.locale.listContinents()
  return response
}

async function fetchLocaleDirect(): Promise<Models.Locale> {
  const endpoint = getApiEndpoint().replace(/\/$/, '')
  const res = await fetch(`${endpoint}/locale`, {
    method: 'GET',
    // The country can change between visits; see getLocalePrefetchScript.
    cache: 'no-store',
    credentials: 'include',
    headers: { 'X-Appwrite-Project': 'console' },
  })
  if (!res.ok) {
    throw new Error(`Failed to fetch locale (${res.status})`)
  }
  return (await res.json()) as Models.Locale
}

/**
 * Query function to fetch user locale information
 *
 * Uses the prefetched locale from HTML boot script or direct `/v1/locale` fetch
 * so marketing/guest pages do not load the full Console SDK.
 * @returns Locale information from the API
 */
export async function fetchLocale(): Promise<Models.Locale> {
  const prefetched = await readPrefetchedLocale()
  const response = prefetched ?? (await fetchLocaleDirect())
  const mockCountry = readMockLocaleCountryCookie()
  if (mockCountry) {
    // The mocked country must not leak into the persisted real visitor country.
    return maskLocaleCountry(response, mockCountry)
  }
  persistVisitorCountryCode(response.countryCode)
  return response
}

function maskLocaleCountry(
  locale: Models.Locale,
  countryCode: string,
): Models.Locale {
  let country = countryCode
  try {
    country =
      new Intl.DisplayNames(['en'], { type: 'region' }).of(countryCode) ??
      countryCode
  } catch {
    // Invalid region codes keep the ISO code as the name.
  }
  return { ...locale, countryCode, country }
}

// ============================================================================
// QUERY OPTIONS
// ============================================================================

/**
 * Countries list from the console locale API - shared by `useCountries`,
 * activity filters, and route loaders so the cache key stays identical.
 */
export function countriesQueryOptions() {
  return queryOptions({
    queryKey: ['countries', 'console'],
    queryFn: fetchCountries,
    staleTime: LONG_STALE_TIME,
  })
}

/**
 * Continents list from the console locale API - shared by `useContinents`
 * and any route loaders so the cache key stays identical.
 */
export function continentsQueryOptions() {
  return queryOptions({
    queryKey: ['continents', 'console'],
    queryFn: fetchContinents,
    staleTime: LONG_STALE_TIME,
  })
}

// ============================================================================
// HOOKS
// ============================================================================

/**
 * Hook to fetch locale codes
 *
 * Uses the console SDK to fetch all available locale codes.
 */
export function localeCodesQueryOptions() {
  return queryOptions({
    queryKey: ['localeCodes', 'console'],
    queryFn: fetchLocaleCodes,
    staleTime: LONG_STALE_TIME,
    gcTime: LONG_STALE_TIME,
  })
}

export function useLocaleCodes() {
  return useQuery(localeCodesQueryOptions())
}

/**
 * Hook to fetch countries
 *
 * Uses the console SDK to fetch all available countries.
 */
export function useCountries() {
  return useQuery(countriesQueryOptions())
}

/**
 * Locale countries list plus code/name lookup maps for display resolution.
 * Prefer this over building a local Map from `useCountries()` in UI.
 */
export function useCountryLookups() {
  const { data, isLoading, isFetched, isError, error, refetch } = useCountries()
  const lookups = useMemo(
    () => buildCountryLookups(data?.countries),
    [data?.countries],
  )

  return {
    lookups,
    countries: data?.countries ?? [],
    isLoading,
    isFetched,
    isError,
    error,
    refetch,
  }
}

/**
 * Hook to fetch continents
 *
 * Uses the console SDK to fetch all available continents.
 */
export function useContinents() {
  return useQuery(continentsQueryOptions())
}

/**
 * Query options for the current user's locale (IP-derived country, etc.).
 */
export function localeQueryOptions() {
  return queryOptions({
    queryKey: ['locale', 'console'],
    queryFn: fetchLocale,
    staleTime: LONG_STALE_TIME,
    gcTime: LONG_STALE_TIME,
    retry: false,
    // One failed lookup is the answer for every screen; route loaders ask again.
    retryOnMount: false,
    refetchOnMount: false,
    refetchOnWindowFocus: false,
    refetchOnReconnect: false,
    enabled: typeof window !== 'undefined',
    meta: { skipInitialLoader: true },
  })
}

async function fetchVisitorCountryCode(): Promise<string | null> {
  const locale = await fetchLocale()
  return normalizeCountryCode(locale.countryCode)
}

/**
 * Client-only visitor country confirmed with locale.get(). CDN/cookie geo must
 * not hydrate this key or pricing would paint the 3-plan grid first.
 */
export function visitorCountryQueryOptions() {
  return queryOptions({
    queryKey: VISITOR_COUNTRY_QUERY_KEY,
    queryFn: fetchVisitorCountryCode,
    staleTime: LONG_STALE_TIME,
    gcTime: LONG_STALE_TIME,
    retry: false,
    retryOnMount: false,
    refetchOnMount: false,
    refetchOnWindowFocus: false,
    refetchOnReconnect: false,
    enabled: typeof window !== 'undefined',
    meta: { skipInitialLoader: true },
  })
}

export async function prefetchVisitorCountry(queryClient: QueryClient) {
  // Do not seed from CDN/cookies on the server. That made pricing SSR "ready"
  // with the 3-plan grid before locale.get() could correct Indian VPN geo.
  if (typeof window === 'undefined') return

  try {
    const locale = await queryClient.ensureQueryData(localeQueryOptions())
    queryClient.setQueryData(
      VISITOR_COUNTRY_QUERY_KEY,
      normalizeCountryCode(locale.countryCode),
    )
  } catch {
    await queryClient
      .ensureQueryData(visitorCountryQueryOptions())
      .catch(() => {})
  }
}

/**
 * Hook to fetch user locale information
 *
 * Uses the console SDK to fetch user's locale information.
 */
export function useLocale() {
  return useQuery(localeQueryOptions())
}

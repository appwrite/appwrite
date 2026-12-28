import { canTrackAnalytics } from '@/lib/cookie-consent/consent-state'
import { isCloudProfile } from '@/lib/console-profiles'
import { isScreenshotModeActive } from '@/lib/screenshot-mode'
import { pageUrlCarriesCredential } from '@/lib/url-credentials'

/** The X pixel of ads account `18ce54yzksc`. */
const X_ADS_PIXEL_ID = 'o798a'
const X_ADS_SCRIPT_SRC = 'https://static.ads-twitter.com/uwt.js'

/** Fire ids of the account's conversion events, from X Ads Events Manager. */
const X_ADS_EVENTS = {
  signUp: 'tw-o798a-qj2mg',
  lead: 'tw-o798a-rnd2n',
  checkout: 'tw-o798a-rnd5i',
  purchase: 'tw-o798a-rnd2m',
} as const

export type XAdsEvent = keyof typeof X_ADS_EVENTS

type XAdsQueue = ((...args: unknown[]) => void) & {
  exe?: (...args: unknown[]) => void
  queue: unknown[][]
  version: string
}

declare global {
  interface Window {
    twq?: XAdsQueue
  }
}

let xAdsPixelLoaded = false

/**
 * X pixel: page views for site retargeting, and the base for conversions.
 * Cloud-only; skipped in screenshot mode, until analytics consent and while
 * the page URL carries a link credential.
 */
export function loadXAdsPixel() {
  if (typeof window === 'undefined') return
  if (!isCloudProfile() || isScreenshotModeActive()) return
  if (!canTrackAnalytics()) return
  // The pixel sends the full page URL; a later call loads it.
  if (pageUrlCarriesCredential()) return
  if (xAdsPixelLoaded) return

  xAdsPixelLoaded = true
  if (!window.twq) {
    const queue = function (...args: unknown[]) {
      if (queue.exe) queue.exe(...args)
      else queue.queue.push(args)
    } as XAdsQueue
    queue.version = '1.1'
    queue.queue = []
    window.twq = queue

    const script = document.createElement('script')
    script.src = X_ADS_SCRIPT_SRC
    script.async = true
    document.head.appendChild(script)
  }
  window.twq('config', X_ADS_PIXEL_ID)
}

/**
 * Sends one conversion to X. Callers dedupe: the OpenAI Ads conversions in
 * `openai-ads.ts` forward here once each one is measured. No email or phone
 * is sent; X attributes the conversion through its own click id.
 */
export function measureXAds(
  event: XAdsEvent,
  conversion: { id: string; value?: number },
) {
  loadXAdsPixel()
  if (!xAdsPixelLoaded || !window.twq) return
  if (pageUrlCarriesCredential()) return

  window.twq('event', X_ADS_EVENTS[event], {
    conversion_id: conversion.id,
    ...(conversion.value ? { value: conversion.value, currency: 'USD' } : {}),
  })
}

import {
  flushPendingPageView,
  getPlausibleInitScript,
  getPlausibleScriptSrc,
} from '@/lib/analytics'
import { startAppwriteAnalytics } from '@/lib/appwrite-analytics'
import { isCloudProfile } from '@/lib/console-profiles'
import { canTrackAnalytics } from '@/lib/cookie-consent/consent-state'
import { pageUrlCarriesCredential } from '@/lib/url-credentials'

let plausibleLoaded = false

function appendScript(
  attributes: Record<string, string | boolean | undefined>,
  inlineContent?: string,
) {
  const script = document.createElement('script')
  for (const [key, value] of Object.entries(attributes)) {
    if (value === undefined || value === false) continue
    if (value === true) {
      script.setAttribute(key, '')
      continue
    }
    script.setAttribute(key, value)
  }
  if (inlineContent) {
    script.textContent = inlineContent
  }
  document.head.appendChild(script)
}

/** Cookieless usage analytics. Safe to call before cookie consent. */
export function loadPlausibleScript() {
  if (typeof window === 'undefined') return
  // Before the guard so a failed SDK chunk load is retried on the next call.
  if (isCloudProfile()) startAppwriteAnalytics()
  if (plausibleLoaded) return
  plausibleLoaded = true

  const plausibleScriptSrc = getPlausibleScriptSrc()
  if (!plausibleScriptSrc) return

  appendScript({}, getPlausibleInitScript())
  appendScript({ src: plausibleScriptSrc, defer: 'true' })
  flushPendingPageView()
}

function deferNonCriticalTracking(callback: () => void): void {
  if (typeof window === 'undefined') {
    callback()
    return
  }

  const requestIdleCallback = window.requestIdleCallback
  if (typeof requestIdleCallback === 'function') {
    requestIdleCallback(() => callback(), { timeout: 4000 })
    return
  }

  window.setTimeout(callback, 2500)
}

/** How often a credential page is rechecked before loading the ads pixels. */
const CREDENTIAL_RECHECK_MS = 1000

let adsPixelsWaiting = false

function loadAdsPixels() {
  void import('@/lib/openai-ads').then((module) => {
    module.loadOpenAiAdsPixel()
  })
  void import('@/lib/x-ads').then((module) => {
    module.loadXAdsPixel()
  })
}

/**
 * Ads pixels send the full page URL, so they wait while it carries a link
 * credential (`/auth/magic-url`, `/verify-email`, `/join`, `/transfer`) and
 * load once the Console navigates away from it.
 */
function loadAdsPixelsWithoutCredentials() {
  if (!pageUrlCarriesCredential()) {
    loadAdsPixels()
    return
  }
  if (adsPixelsWaiting) return

  adsPixelsWaiting = true
  const timer = window.setInterval(() => {
    const consented = canTrackAnalytics()
    if (consented && pageUrlCarriesCredential()) return
    window.clearInterval(timer)
    adsPixelsWaiting = false
    // Consent withdrawn while waiting: a later grant calls this again.
    if (consented) loadAdsPixels()
  }, CREDENTIAL_RECHECK_MS)
}

/** Sentry and ads pixels. Call only after analytics consent. */
export function loadTrackingScriptsAfterConsent() {
  if (typeof window === 'undefined') return

  deferNonCriticalTracking(() => {
    // Idempotent. A failed/early call must be allowed to retry.
    // Sentry redacts query strings itself (`lib/sentry/redact-url.ts`).
    void import('@/lib/sentry/init-client').then((module) => {
      module.initSentryClient()
    })
    if (isCloudProfile()) {
      loadAdsPixelsWithoutCredentials()
    }
  })
}

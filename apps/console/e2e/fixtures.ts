import { test as base, type BrowserContext } from '@playwright/test'
import { proxyConsoleOrigin } from './helpers/console-origin'
import {
  installCommunitySupportWizardHandler,
  seedAcceptedCookieConsent,
} from './helpers/cookie-banner'

export type Options = {
  /** Pages talk to the live API rather than mocks. */
  liveApi: boolean
}

/**
 * Ad pixel scripts and beacons. Consent is accepted in every test, so without
 * this a sign-up or upgrade spec sends real conversions to the ad accounts.
 */
const AD_PIXEL_URLS = [
  'https://bzrcdn.openai.com/**',
  'https://static.ads-twitter.com/**',
  'https://analytics.twitter.com/**',
  'https://t.co/i/**',
]

/** Serves every ad pixel request as an empty file, so nothing reaches them. */
async function blockAdPixels(context: BrowserContext) {
  for (const url of AD_PIXEL_URLS) {
    await context.route(url, (route) =>
      route.fulfill({ contentType: 'text/javascript', body: '' }),
    )
  }
}

/**
 * Default e2e test fixture. Cookie consent is accepted before page scripts
 * run, ad pixels are blocked, and the community-support wizard is
 * auto-dismissed if it appears, so neither overlay blocks the console.
 */
export const test = base.extend<Options>({
  liveApi: [false, { option: true }],
  context: async ({ context, liveApi }, provide) => {
    if (liveApi) await proxyConsoleOrigin(context)
    await provide(context)
  },
  page: async ({ page, context }, provide) => {
    await seedAcceptedCookieConsent(context)
    await blockAdPixels(context)
    await installCommunitySupportWizardHandler(page)
    await provide(page)
  },
})

export { expect } from '@playwright/test'

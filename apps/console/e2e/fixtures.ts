import { test as base } from '@playwright/test'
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
 * Default e2e test fixture. Cookie consent is accepted before page scripts
 * run, and the community-support wizard is auto-dismissed if it appears, so
 * neither overlay blocks the console.
 */
export const test = base.extend<Options>({
  liveApi: [false, { option: true }],
  context: async ({ context, liveApi }, use) => {
    if (liveApi) await proxyConsoleOrigin(context)
    await use(context)
  },
  page: async ({ page, context }, use) => {
    await seedAcceptedCookieConsent(context)
    await installCommunitySupportWizardHandler(page)
    await use(page)
  },
})

export { expect } from '@playwright/test'

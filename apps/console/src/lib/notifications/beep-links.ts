import { MARKETING_SITE_ORIGIN } from '@/lib/marketing/urls'

/** Where to get Appwrite Beep, the Appwrite Cloud mobile app. */
export const BEEP_APP_STORE_URL = 'https://apps.apple.com/app/id6831213827'
export const BEEP_GOOGLE_PLAY_URL =
  'https://play.google.com/store/apps/details?id=io.appwrite.beep'

/** The Beep product page, where both store buttons are. */
export const BEEP_PRODUCT_PATH = '/products/beep'

/**
 * One link for any phone, as encoded in the Console's QR code: `/beep` sends
 * each device to its own store.
 */
export const BEEP_INSTALL_URL = `${MARKETING_SITE_ORIGIN}/beep`

/**
 * Where `/beep` sends a device: the App Store on iPhone and iPad, Google Play
 * on Android, and the product page on a computer, where there is no store to
 * pick. iPadOS Safari says it's a Mac; a touch screen gives it away, which
 * only the browser knows, so pass `touchPoints` there.
 */
export function getBeepInstallUrl(
  userAgent: string | null | undefined,
  touchPoints = 0,
): string {
  const agent = userAgent ?? ''
  if (
    agent.includes('iPhone') ||
    agent.includes('iPad') ||
    agent.includes('iPod') ||
    (isMacUserAgent(agent) && touchPoints > 1)
  ) {
    return BEEP_APP_STORE_URL
  }
  if (agent.includes('Android')) return BEEP_GOOGLE_PLAY_URL
  return BEEP_PRODUCT_PATH
}

/** A Mac, or an iPad that says it's one: the server can't tell them apart. */
export function isMacUserAgent(userAgent: string | null | undefined): boolean {
  return (userAgent ?? '').includes('Macintosh')
}

import { createFileRoute, redirect } from '@tanstack/react-router'
import {
  BEEP_APP_STORE_URL,
  BEEP_PRODUCT_PATH,
  getBeepInstallUrl,
  isMacUserAgent,
} from '@/lib/notifications/beep-links'

/** The target depends on the device, so caches must not share it. */
const PRIVATE_HEADERS = {
  'Cache-Control': 'private, no-store',
  Vary: 'User-Agent',
}

/**
 * For a browser that says it's a Mac: iPadOS Safari does too, and only the
 * browser knows it has a touch screen, so the page picks the target there.
 */
const MAC_PAGE = `<!doctype html><html><head><meta charset="utf-8"><meta name="robots" content="noindex"><title>Appwrite Beep</title><script>location.replace(navigator.maxTouchPoints > 1 ? ${JSON.stringify(BEEP_APP_STORE_URL)} : ${JSON.stringify(BEEP_PRODUCT_PATH)})</script><noscript><meta http-equiv="refresh" content="0;url=${BEEP_PRODUCT_PATH}"></noscript></head><body></body></html>`

/**
 * One install link for Appwrite Beep, as the Console's QR code encodes it:
 * https://appwrite.io/beep opens the App Store on iPhone and iPad, Google Play
 * on Android, and the Beep page on a computer.
 *
 * Phones get a server 302, so a scan goes straight to the store.
 */
export const Route = createFileRoute('/beep')({
  ssr: true,
  server: {
    handlers: {
      GET: ({ request }) => {
        const userAgent = request.headers.get('user-agent')
        if (isMacUserAgent(userAgent)) {
          return new Response(MAC_PAGE, {
            headers: {
              ...PRIVATE_HEADERS,
              'Content-Type': 'text/html; charset=utf-8',
            },
          })
        }
        return new Response(null, {
          status: 302,
          headers: {
            ...PRIVATE_HEADERS,
            Location: getBeepInstallUrl(userAgent),
          },
        })
      },
    },
  },
  beforeLoad: () => {
    const target =
      typeof navigator === 'undefined'
        ? BEEP_PRODUCT_PATH
        : getBeepInstallUrl(navigator.userAgent, navigator.maxTouchPoints)
    if (target === BEEP_PRODUCT_PATH) {
      throw redirect({
        to: '/products/$productId',
        params: { productId: 'beep' },
        replace: true,
      })
    }
    throw redirect({ href: target, statusCode: 302, replace: true })
  },
})

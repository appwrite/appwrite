import { lazy, Suspense, useCallback, useMemo, useState } from 'react'
import { useAuth } from '@/components/global/auth/RequireAuth'
import { useScreenshotMode } from '@/components/global/providers/ScreenshotMode'
import { trackEvent } from '@/lib/analytics'
import {
  BEEP_HEADER_PROMO_BANNER_ID,
  BEEP_PROMO_BANNER_ID,
  getConsoleBannerById,
  isConsoleBannerScheduled,
  setDebugConsoleBannerPreviewEnabled,
  useDebugConsoleBannerPreviews,
} from '@/lib/console-banners'
import {
  isBeepHeaderPromoVisible,
  usesBeep,
} from '@/lib/console-banners/beep-header-promo'
import { isConsoleBannerDismissed } from '@/lib/console-banners/dismissed-prefs'
import { useLazyDismissConsoleBanner } from '@/lib/console-banners/use-dismiss-console-banner'
import { useIsRewindPromoVisible } from '@/lib/console-banners/use-rewind-promo-visibility'

// The phone carries its animation, card and sheet; it loads only for people
// who will see it, so the header stays light the rest of the year.
const BeepHeaderPhone = lazy(() =>
  import('@/components/global/shared/beep-header/BeepHeaderPhone').then(
    (m) => ({ default: m.BeepHeaderPhone }),
  ),
)

const BEEP_HEADER_PROMO_BANNER = getConsoleBannerById(
  BEEP_HEADER_PROMO_BANNER_ID,
)!

function reportShown() {
  // Debug previews outside the week are staff looking, not users.
  if (!isConsoleBannerScheduled(BEEP_HEADER_PROMO_BANNER)) return
  trackEvent('Beep Header Promo Shown')
}

/**
 * Appwrite Beep, as a small phone in the console header that buzzes now and
 * then and nudges the icons beside it. Shown during
 * `BEEP_HEADER_PROMO_BANNER`'s week on Cloud, until dismissed, and never to
 * someone who already uses Beep.
 */
export function BeepHeaderPromo() {
  const { account } = useAuth()
  const { isScreenshotModeActive } = useScreenshotMode()
  const isRewindPromoVisible = useIsRewindPromoVisible()
  const { isPreviewEnabled } = useDebugConsoleBannerPreviews()
  const dismissBanner = useLazyDismissConsoleBanner()
  const [optimisticDismissed, setOptimisticDismissed] = useState(false)

  const user = account as
    | {
        prefs?: Record<string, unknown>
        targets?: ReadonlyArray<{ providerType: string }>
      }
    | null
    | undefined
  const prefs = user?.prefs
  const dismissedFromPrefs = useMemo(
    () =>
      isConsoleBannerDismissed(prefs, BEEP_HEADER_PROMO_BANNER_ID) ||
      isConsoleBannerDismissed(prefs, BEEP_PROMO_BANNER_ID),
    [prefs],
  )

  const dismiss = useCallback(() => {
    setOptimisticDismissed(true)
    // A debug preview ignores dismissal, so turn it off; dismissing a preview
    // outside the week would also hide the phone when the week comes.
    setDebugConsoleBannerPreviewEnabled(BEEP_HEADER_PROMO_BANNER_ID, false)
    if (isConsoleBannerScheduled(BEEP_HEADER_PROMO_BANNER)) {
      dismissBanner.mutate(BEEP_HEADER_PROMO_BANNER_ID)
    }
  }, [dismissBanner])

  const visible =
    !!user &&
    !isScreenshotModeActive &&
    // One promotion at a time.
    !isRewindPromoVisible &&
    isBeepHeaderPromoVisible({
      preview: isPreviewEnabled(BEEP_HEADER_PROMO_BANNER_ID),
      dismissed: optimisticDismissed || dismissedFromPrefs,
      usesBeep: usesBeep(user),
    })

  if (!visible) return null

  return (
    <Suspense fallback={null}>
      <BeepHeaderPhone onShown={reportShown} onDismiss={dismiss} />
    </Suspense>
  )
}

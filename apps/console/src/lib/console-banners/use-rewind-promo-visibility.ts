import { useMemo } from 'react'
import { useLocation } from '@tanstack/react-router'
import { useAuth } from '@/components/global/auth/RequireAuth'
import { useScreenshotMode } from '@/components/global/providers/ScreenshotMode'
import { useIsMarketingPage } from '@/hooks/use-is-marketing-page'
import { getConsoleBannerById, REWIND_PROMO_BANNER_ID } from './catalog'
import { useDebugConsoleBannerPreviews } from './debug-preview'
import { isConsoleBannerDismissed } from './dismissed-prefs'
import { isFullscreenWizardPath } from './init-recap-promo-path'
import { isConsoleBannerVisible } from './visibility'

const REWIND_PROMO_BANNER = getConsoleBannerById(REWIND_PROMO_BANNER_ID)!

/** Whether Rewind is promoted, as a strip or a card: in the console, for people signed in. */
export function useIsRewindPromoVisible(): boolean {
  const { pathname } = useLocation()
  const { account, isAuthenticated } = useAuth()
  const { isScreenshotModeActive } = useScreenshotMode()
  const { isPreviewEnabled } = useDebugConsoleBannerPreviews()
  const isMarketing = useIsMarketingPage()
  const prefs = (
    account as { prefs?: Record<string, unknown> } | null | undefined
  )?.prefs
  const dismissed = useMemo(
    () => isConsoleBannerDismissed(prefs, REWIND_PROMO_BANNER_ID),
    [prefs],
  )
  return (
    isAuthenticated &&
    !isMarketing &&
    !isScreenshotModeActive &&
    pathname !== '/rewind' &&
    !isFullscreenWizardPath(pathname) &&
    isConsoleBannerVisible(REWIND_PROMO_BANNER, {
      preview: isPreviewEnabled(REWIND_PROMO_BANNER_ID),
      dismissed,
    })
  )
}

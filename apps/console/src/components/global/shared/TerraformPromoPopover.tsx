import {
  lazy,
  Suspense,
  useEffect,
  useMemo,
  useState,
  type ReactNode,
} from 'react'
import { useAuth } from '@/components/global/auth/RequireAuth'
import { useScreenshotMode } from '@/components/global/providers/ScreenshotMode'
import {
  getConsoleBannerById,
  isConsoleBannerScheduled,
  isConsoleBannerVisible,
  setDebugConsoleBannerPreviewEnabled,
  TERRAFORM_PROMO_BANNER_ID,
  useDebugConsoleBannerPreviews,
} from '@/lib/console-banners'
import { trackEvent } from '@/lib/analytics'
import { isConsoleBannerDismissed } from '@/lib/console-banners/dismissed-prefs'
import { useLazyDismissConsoleBanner } from '@/lib/console-banners/use-dismiss-console-banner'

// The card carries the popover, snippet and icon; it loads only while the
// promo runs, so the header stays light the rest of the year.
const TerraformPromoCard = lazy(() =>
  import('@/components/global/shared/TerraformPromoCard').then((m) => ({
    default: m.TerraformPromoCard,
  })),
)

const TERRAFORM_PROMO_BANNER = getConsoleBannerById(TERRAFORM_PROMO_BANNER_ID)!

/** Lets the header settle first, so the card pops out of the button. */
const POP_DELAY_MS = 800

function reportShown() {
  // Debug previews outside the week are staff looking, not users.
  if (!isConsoleBannerScheduled(TERRAFORM_PROMO_BANNER)) return
  trackEvent('Terraform Promo Shown')
}

/**
 * Announces the Terraform provider from the project header's Connect button
 * during `TERRAFORM_PROMO_BANNER`'s week. Outside it, or once dismissed, the
 * button renders unchanged.
 */
export function TerraformPromoPopover({
  projectId,
  activated,
  connectOpen,
  onSetUp,
  children,
}: {
  projectId: string
  /**
   * The project has received its first request. Until then the activation
   * bar owns the header with its own ways to connect.
   */
  activated: boolean
  /** The Connect dialog is open, so the card steps aside. */
  connectOpen: boolean
  /** Opens the Connect dialog on its Terraform tab. */
  onSetUp: () => void
  /** The Connect button, used as the card's anchor. */
  children: ReactNode
}) {
  const { account } = useAuth()
  const { isScreenshotModeActive } = useScreenshotMode()
  const { isPreviewEnabled } = useDebugConsoleBannerPreviews()
  const dismissBanner = useLazyDismissConsoleBanner()
  const [optimisticDismissed, setOptimisticDismissed] = useState(false)
  const [popped, setPopped] = useState(false)

  const prefs = (
    account as { prefs?: Record<string, unknown> } | null | undefined
  )?.prefs
  const dismissedFromPrefs = useMemo(
    () => isConsoleBannerDismissed(prefs, TERRAFORM_PROMO_BANNER_ID),
    [prefs],
  )

  const eligible =
    activated &&
    !isScreenshotModeActive &&
    isConsoleBannerVisible(TERRAFORM_PROMO_BANNER, {
      preview: isPreviewEnabled(TERRAFORM_PROMO_BANNER_ID),
      dismissed: optimisticDismissed || dismissedFromPrefs,
    })

  useEffect(() => {
    if (!eligible) return
    const timer = window.setTimeout(() => setPopped(true), POP_DELAY_MS)
    return () => window.clearTimeout(timer)
  }, [eligible])

  if (!eligible || !popped) return <>{children}</>

  const dismiss = () => {
    setOptimisticDismissed(true)
    // A debug preview ignores dismissal, so turn it off; dismissing a preview
    // outside the week would also hide the card when the week comes.
    setDebugConsoleBannerPreviewEnabled(TERRAFORM_PROMO_BANNER_ID, false)
    if (isConsoleBannerScheduled(TERRAFORM_PROMO_BANNER)) {
      dismissBanner.mutate(TERRAFORM_PROMO_BANNER_ID)
    }
  }

  return (
    <Suspense fallback={children}>
      <TerraformPromoCard
        projectId={projectId}
        open={!connectOpen}
        onShown={reportShown}
        onDismiss={dismiss}
        onSetUp={() => {
          dismiss()
          onSetUp()
        }}
      >
        {children}
      </TerraformPromoCard>
    </Suspense>
  )
}

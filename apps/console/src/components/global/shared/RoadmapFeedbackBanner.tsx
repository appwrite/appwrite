import { lazy, Suspense, useEffect, useState } from 'react'
import { useLocation, useParams } from '@tanstack/react-router'
import { MessageSquareText, X } from 'lucide-react'
import { useAuth } from '@/components/global/auth/RequireAuth'
import { useScreenshotMode } from '@/components/global/providers/ScreenshotMode'
import {
  HeaderAlertBar,
  headerAlertGhostButtonClass,
  headerAlertOutlineButtonClass,
} from '@/components/global/shared/HeaderAlertBar'
import { useIsMarketingPage } from '@/hooks/use-is-marketing-page'
import { analyticsAttrs } from '@/lib/analytics-actions'
import {
  getConsoleBannerById,
  isConsoleBannerVisible,
  isFullscreenWizardPath,
  ROADMAP_FEEDBACK_BANNER_ID,
  useDebugConsoleBannerPreviews,
} from '@/lib/console-banners'
import { isConsoleBannerDismissed } from '@/lib/console-banners/dismissed-prefs'
import { useLazyDismissConsoleBanner } from '@/lib/console-banners/use-dismiss-console-banner'
import { useRoadmapFeedbackAudience } from '@/lib/console-banners/use-roadmap-feedback-audience'
import { useT } from '@/lib/i18n/translate'
import { cn } from '@/lib/utils'

const ROADMAP_FEEDBACK_BANNER = getConsoleBannerById(
  ROADMAP_FEEDBACK_BANNER_ID,
)!

const loadRoadmapFeedback = () =>
  import('@/components/global/shared/RoadmapFeedback')

// The form and the feedback client load when someone reaches for the button.
const RoadmapFeedbackLazy = lazy(() =>
  loadRoadmapFeedback().then((m) => ({ default: m.RoadmapFeedback })),
)

const ENTRANCE_MS = 300

/** After one entrance, later mounts show the banner without animating. */
let entrancePlayed = false

/**
 * Header strip asking customers on every plan who signed up at least 90 days
 * ago what the 2027 roadmap should hold. Sending answers or dismissing the
 * strip hides it for good on that account.
 */
export function RoadmapFeedbackBanner() {
  const t = useT()
  const location = useLocation()
  const params = useParams({ strict: false })
  const { account } = useAuth()
  const { isScreenshotModeActive } = useScreenshotMode()
  const { isPreviewEnabled } = useDebugConsoleBannerPreviews()
  const isMarketing = useIsMarketingPage()
  const dismissBanner = useLazyDismissConsoleBanner()
  const [optimisticDismissed, setOptimisticDismissed] = useState(false)
  const [formRequested, setFormRequested] = useState(false)
  const [formOpen, setFormOpen] = useState(false)
  const [expanded, setExpanded] = useState(() => entrancePlayed)

  const preview = isPreviewEnabled(ROADMAP_FEEDBACK_BANNER_ID)
  const scheduled = isConsoleBannerVisible(ROADMAP_FEEDBACK_BANNER, {
    preview,
    dismissed:
      optimisticDismissed ||
      isConsoleBannerDismissed(account?.prefs, ROADMAP_FEEDBACK_BANNER_ID),
  })
  const audience = useRoadmapFeedbackAudience({
    enabled: scheduled,
    viewedOrganizationId: params.orgId,
  })

  const showBanner =
    scheduled &&
    !isMarketing &&
    !isScreenshotModeActive &&
    !isFullscreenWizardPath(location.pathname) &&
    (preview || audience.status === 'eligible')

  // The audience resolves after the page is up, so the strip eases in once
  // instead of pushing the page down in a single frame.
  useEffect(() => {
    if (!showBanner) {
      setExpanded(false)
      return
    }
    if (entrancePlayed) {
      setExpanded(true)
      return
    }
    const frame = requestAnimationFrame(() => setExpanded(true))
    const timer = window.setTimeout(() => {
      entrancePlayed = true
    }, ENTRANCE_MS)
    return () => {
      cancelAnimationFrame(frame)
      clearTimeout(timer)
    }
  }, [showBanner])

  const dismiss = () => {
    setOptimisticDismissed(true)
    dismissBanner.mutate(ROADMAP_FEEDBACK_BANNER_ID)
  }

  const openForm = () => {
    setFormRequested(true)
    setFormOpen(true)
  }

  return (
    <>
      {showBanner ? (
        <div
          className={cn(
            'grid w-full shrink-0',
            !entrancePlayed &&
              'transition-[grid-template-rows] duration-300 ease-out motion-reduce:transition-none',
            expanded ? 'grid-rows-[1fr]' : 'grid-rows-[0fr]',
          )}
        >
          <div className="min-h-0 overflow-hidden">
            <HeaderAlertBar
              variant="info"
              icon={MessageSquareText}
              role="region"
              aria-label={t('2027 roadmap feedback')}
              action={
                <div className="flex w-full items-center gap-1 sm:w-auto">
                  <button
                    type="button"
                    className={headerAlertOutlineButtonClass('info')}
                    onClick={openForm}
                    onPointerEnter={() => void loadRoadmapFeedback()}
                    onFocus={() => void loadRoadmapFeedback()}
                    {...analyticsAttrs(ROADMAP_FEEDBACK_BANNER.event!)}
                  >
                    {t('Share feedback')}
                  </button>
                  <button
                    type="button"
                    aria-label={t('Dismiss banner')}
                    className={cn(
                      headerAlertGhostButtonClass('info'),
                      'ms-auto w-8 px-0 sm:ms-0',
                    )}
                    onClick={dismiss}
                    {...analyticsAttrs('roadmap-feedback-banner-dismiss')}
                  >
                    <X className="h-4 w-4" aria-hidden />
                  </button>
                </div>
              }
            >
              {t(
                "We are planning Appwrite's 2027 roadmap. Tell us how Appwrite worked for you in 2026 and what should come next.",
              )}
            </HeaderAlertBar>
          </div>
        </div>
      ) : null}
      {/* Mounted apart from the strip: sending the answers dismisses the
          strip while the form still shows its confirmation. */}
      {formRequested ? (
        <Suspense fallback={null}>
          <RoadmapFeedbackLazy
            open={formOpen}
            onOpenChange={setFormOpen}
            organizationId={
              audience.status === 'eligible'
                ? audience.organizationId
                : undefined
            }
            onSubmitted={dismiss}
          />
        </Suspense>
      ) : null}
    </>
  )
}

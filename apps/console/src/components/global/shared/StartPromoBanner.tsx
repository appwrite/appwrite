import { useEffect, useMemo, useRef, useState, type MouseEvent } from 'react'
import { Link, useLocation } from '@tanstack/react-router'
import { X } from 'lucide-react'
import { useAuth } from '@/components/global/auth/RequireAuth'
import { useScreenshotMode } from '@/components/global/providers/ScreenshotMode'
import { analyticsAttrs } from '@/lib/analytics-actions'
import {
  getConsoleBannerById,
  isConsoleBannerVisible,
  isFullscreenWizardPath,
  isGuestConsoleBannerDismissed,
  persistGuestConsoleBannerDismiss,
  START_PROMO_BANNER_ID,
  useDebugConsoleBannerPreviews,
} from '@/lib/console-banners'
import { resolveStartPromoBannerContent } from '@/lib/console-banners/start-promo-content'
import { useStartPromoBannerAudience } from '@/lib/console-banners/use-start-promo-banner-audience'
import { cn } from '@/lib/utils'
import { useT } from '@/lib/i18n/translate'
import { useIsMarketingPage } from '@/hooks/use-is-marketing-page'
import { useMarketingIdleReady } from '@/hooks/use-marketing-idle-ready'
import { useVisitorCountryCode } from '@/hooks/use-visitor-country'
import { useLazyDismissConsoleBanner } from '@/lib/console-banners/use-dismiss-console-banner'
import { isConsoleBannerDismissed } from '@/lib/console-banners/dismissed-prefs'

const START_PROMO_IMAGE_MASK_STYLE = {
  WebkitMaskImage:
    'linear-gradient(to right, #000 30%, transparent 72%), linear-gradient(to bottom, #000 62%, transparent 86%)',
  WebkitMaskComposite: 'source-in',
  maskImage:
    'linear-gradient(to right, #000 30%, transparent 72%), linear-gradient(to bottom, #000 62%, transparent 86%)',
  maskComposite: 'intersect',
} as const

const BLOG_POST_SLUG = 'introducing-appwrite-cloud-start-plan'

/** After a completed entrance, remounts show the banner without animating. */
let startPromoBannerSkipEntrance = false

const START_PROMO_BANNER_ENTRANCE_MS = 300
/** Ignore brief eligible flashes while async gates settle. */
const START_PROMO_BANNER_STABLE_MS = 50

export function StartPromoBanner() {
  const t = useT()
  const location = useLocation()
  const { account, isAuthenticated } = useAuth()
  const { isScreenshotModeActive } = useScreenshotMode()
  const { isPreviewEnabled } = useDebugConsoleBannerPreviews()
  const dismissBanner = useLazyDismissConsoleBanner()
  const isMarketing = useIsMarketingPage()
  const localeReady = useMarketingIdleReady(!isMarketing)
  const audience = useStartPromoBannerAudience({ enabled: localeReady })
  const countryCode = useVisitorCountryCode({ enabled: localeReady })
  const promoContent = resolveStartPromoBannerContent(countryCode)
  // Launch and expansion countries run on separate schedules and dismissals.
  const bannerId = promoContent?.bannerId ?? START_PROMO_BANNER_ID
  const banner = getConsoleBannerById(bannerId)!
  const [optimisticDismissed, setOptimisticDismissed] = useState(false)
  const guestDismissed = useMemo(
    () => isGuestConsoleBannerDismissed(bannerId),
    [bannerId],
  )
  const [mountExpanded, setMountExpanded] = useState(
    () => startPromoBannerSkipEntrance,
  )
  const [stableShow, setStableShow] = useState(
    () => startPromoBannerSkipEntrance,
  )
  const showBannerRef = useRef(false)

  const preview = isPreviewEnabled(bannerId)

  const dismissedFromPrefs = useMemo(
    () =>
      isConsoleBannerDismissed(
        (account as { prefs?: Record<string, unknown> } | null | undefined)
          ?.prefs,
        bannerId,
      ),
    [account?.prefs, bannerId],
  )

  const dismissed =
    optimisticDismissed ||
    dismissedFromPrefs ||
    (!isAuthenticated && guestDismissed)

  const scheduledVisible = isConsoleBannerVisible(banner, {
    preview,
    dismissed,
    country: countryCode,
  })

  const showBanner =
    scheduledVisible &&
    !isScreenshotModeActive &&
    !isFullscreenWizardPath(location.pathname) &&
    (preview || audience.status === 'eligible')

  showBannerRef.current = showBanner

  const renderBanner = showBanner && stableShow

  const showExpanded =
    renderBanner && (startPromoBannerSkipEntrance || mountExpanded)

  const animateEntrance = renderBanner && !startPromoBannerSkipEntrance

  useEffect(() => {
    if (!showBanner) {
      setStableShow(false)
      setMountExpanded(false)
      return
    }
    if (startPromoBannerSkipEntrance) {
      setStableShow(true)
      setMountExpanded(true)
      return
    }
    const stableTimer = window.setTimeout(() => {
      if (!showBannerRef.current) return
      setStableShow(true)
    }, START_PROMO_BANNER_STABLE_MS)
    return () => clearTimeout(stableTimer)
  }, [showBanner])

  useEffect(() => {
    if (!renderBanner) {
      setMountExpanded(false)
      return
    }
    if (startPromoBannerSkipEntrance) {
      setMountExpanded(true)
      return
    }
    const frame = requestAnimationFrame(() => {
      if (!showBannerRef.current) return
      setMountExpanded(true)
    })
    return () => cancelAnimationFrame(frame)
  }, [renderBanner])

  useEffect(() => {
    if (!renderBanner || !mountExpanded || startPromoBannerSkipEntrance) {
      return
    }
    const timer = window.setTimeout(() => {
      if (!showBannerRef.current) return
      startPromoBannerSkipEntrance = true
    }, START_PROMO_BANNER_ENTRANCE_MS)
    return () => clearTimeout(timer)
  }, [renderBanner, mountExpanded])

  if (!renderBanner || !promoContent) {
    return null
  }

  const handleDismiss = (event: MouseEvent<HTMLButtonElement>) => {
    event.preventDefault()
    event.stopPropagation()
    setOptimisticDismissed(true)
    if (isAuthenticated) {
      dismissBanner.mutate(bannerId)
      return
    }
    persistGuestConsoleBannerDismiss(bannerId)
  }

  const headline = t(promoContent.headline)
  const subline = t(promoContent.subline)
  const ctaLabel = t('Learn more')

  return (
    <div
      className={cn(
        'grid w-full shrink-0',
        animateEntrance &&
          'transition-[grid-template-rows] duration-300 ease-out motion-reduce:transition-none',
        showExpanded ? 'grid-rows-[1fr]' : 'grid-rows-[0fr]',
      )}
    >
      <div className="min-h-0 overflow-hidden">
        <div
          className={cn(
            'relative isolate w-full overflow-hidden border-b border-[#2d2d31]',
            'bg-[linear-gradient(to_right,#0d0d10_0%,#131316_34%,#19191c_62%)]',
            animateEntrance &&
              'transition-opacity duration-300 ease-out motion-reduce:transition-none',
            showExpanded ? 'opacity-100' : 'opacity-0',
          )}
        >
          <Link
            to="/blog/post/$slug"
            params={{ slug: BLOG_POST_SLUG }}
            {...analyticsAttrs(banner.event!)}
            aria-label={`${headline}. ${subline} ${ctaLabel}`}
            className="group relative z-0 flex w-full cursor-pointer items-center justify-between gap-3 py-3 ps-4 pe-12 transition-colors hover:bg-white/[0.03] focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring focus-visible:ring-inset sm:min-h-28 sm:justify-center sm:gap-7 sm:px-9 sm:pe-12"
          >
            <div
              aria-hidden
              className="pointer-events-none absolute inset-y-0 start-0 w-[min(60%,360px)] overflow-hidden sm:w-[min(42%,360px)]"
            >
              <img
                src={promoContent.imageSrc}
                alt=""
                className="absolute start-[-28px] top-[-60px] h-[240px] w-auto max-w-none opacity-40 sm:start-[-40px] sm:top-[-92px] sm:h-[360px] sm:opacity-90"
                style={START_PROMO_IMAGE_MASK_STYLE}
              />
            </div>

            <div className="relative z-10 flex min-w-0 flex-col items-start gap-0.5 text-start sm:gap-1">
              <p className="truncate text-[16px] font-medium leading-tight tracking-[-0.02em] text-[#fafafa] sm:text-[22px] md:text-[26px]">
                {headline}
                <span className="text-[#fd366e]">_</span>
              </p>
              <p className="line-clamp-2 max-w-[min(100%,520px)] text-[12px] leading-snug text-[#c9c9d1] sm:line-clamp-none sm:truncate sm:text-[15px]">
                {subline}
              </p>
            </div>

            <span
              aria-hidden
              className="relative z-10 mx-2 hidden h-11 w-px shrink-0 bg-[#2d2d31] md:inline"
            />

            <div className="relative z-10 hidden shrink-0 items-center gap-5 md:flex">
              <span className="inline-flex h-9 items-center justify-center rounded-lg bg-[#fd366e] px-[18px] text-[14px] font-normal text-white transition-colors group-hover:bg-[#fd366e]/90">
                {ctaLabel}
              </span>
              <div className="flex items-baseline gap-1.5 whitespace-nowrap text-[#fafafa]">
                <span className="text-[24px] font-medium tracking-[-0.02em]">
                  $10
                </span>
                <span className="text-[14px] text-[#a8a8b3]">
                  {t('/month')}
                </span>
              </div>
            </div>

            <span className="relative z-10 inline-flex h-8 shrink-0 items-center justify-center rounded-lg bg-[#fd366e] px-3 text-[13px] font-medium text-white transition-colors group-hover:bg-[#fd366e]/90 md:hidden">
              {ctaLabel}
            </span>
          </Link>

          <button
            type="button"
            onClick={handleDismiss}
            onPointerDown={(event) => event.stopPropagation()}
            disabled={dismissBanner.isPending}
            aria-label={t('Dismiss banner')}
            className="absolute end-2 top-1/2 z-20 flex h-8 w-8 -translate-y-1/2 cursor-pointer items-center justify-center rounded-md text-[#a8a8b3] transition-colors hover:bg-white/5 hover:text-[#fafafa] disabled:opacity-50 sm:end-3 sm:top-2 sm:translate-y-0"
          >
            <X className="h-4 w-4" aria-hidden />
          </button>
        </div>
      </div>
    </div>
  )
}

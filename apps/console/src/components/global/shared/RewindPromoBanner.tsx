import { useEffect, useState } from 'react'
import { Link } from '@tanstack/react-router'
import { X } from 'lucide-react'
import { useAnalytics } from '@/hooks/use-analytics'
import { analyticsAttrs } from '@/lib/analytics-actions'
import {
  REWIND_PROMO_BANNER_ID,
  setDebugConsoleBannerPreviewEnabled,
} from '@/lib/console-banners'
import { useLazyDismissConsoleBanner } from '@/lib/console-banners/use-dismiss-console-banner'
import { useIsRewindPromoVisible } from '@/lib/console-banners/use-rewind-promo-visibility'
import { useT } from '@/lib/i18n/translate'
import { REWIND_EVENTS } from '@/lib/rewind/analytics'

/** Once per page load, however often the header comes and goes. */
let hasReportedShown = false

/** Header strip that opens Rewind 2026. Only the close button dismisses it. */
export function RewindPromoBanner() {
  const t = useT()
  const isVisible = useIsRewindPromoVisible()
  const dismissBanner = useLazyDismissConsoleBanner()
  const [isClosed, setIsClosed] = useState(false)

  const { track } = useAnalytics()

  const isShown = isVisible && !isClosed
  useEffect(() => {
    if (!isShown || hasReportedShown) return
    hasReportedShown = true
    track(REWIND_EVENTS.bannerShown)
  }, [isShown, track])

  if (!isShown) return null

  const dismiss = () => {
    setIsClosed(true)
    setDebugConsoleBannerPreviewEnabled(REWIND_PROMO_BANNER_ID, false)
    dismissBanner.mutate(REWIND_PROMO_BANNER_ID)
  }

  return (
    <div className="relative isolate min-h-14 w-full overflow-hidden border-b border-[#2d2d31] bg-[#131316]"
    >
      <Link
        to="/rewind"
        {...analyticsAttrs('rewind-banner-open')}
        className="group flex min-h-14 w-full items-center justify-center gap-3 bg-[radial-gradient(50%_200%_at_50%_50%,rgba(253,54,110,0.2),transparent)] pe-11 ps-3 transition-colors hover:bg-white/[0.03] focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-inset focus-visible:ring-ring sm:gap-4 sm:px-12"
      >
        <img
          src="/images/console/banners/rewind-2026.webp"
          alt="2026"
          width={804}
          height={244}
          className="h-7 w-auto shrink-0 sm:h-9"
        />
        <p className="min-w-0 truncate text-[13px] font-medium text-[#fafafa] sm:text-[14px]">
          <span className="sm:hidden">{t('Appwrite Rewind 2026')}</span>
          <span className="hidden sm:inline">
            {t('Take a look back at your year on Appwrite.')}
          </span>
        </p>
        <span className="inline-flex h-7 shrink-0 items-center rounded-md bg-[#fd366e] px-3 text-[12px] font-medium text-white transition-colors group-hover:bg-[#fd366e]/90">
          {t('Open Rewind')}
        </span>
      </Link>
      <button
        type="button"
        onClick={dismiss}
        {...analyticsAttrs('rewind-banner-dismiss')}
        aria-label={t('Dismiss banner')}
        className="absolute end-1 top-1/2 flex size-8 -translate-y-1/2 cursor-pointer items-center justify-center rounded-md text-[#a8a8b3] transition-colors hover:bg-white/5 hover:text-[#fafafa] focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring sm:end-3"
      >
        <X className="size-4" aria-hidden />
      </button>
    </div>
  )
}

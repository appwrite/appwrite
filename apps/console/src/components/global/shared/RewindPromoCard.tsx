import { useLayoutEffect, useState } from 'react'
import { createPortal } from 'react-dom'
import { Link } from '@tanstack/react-router'
import { X } from 'lucide-react'
import { analyticsAttrs } from '@/lib/analytics-actions'
import { consoleBannerFloatingCardShellClassName } from '@/lib/console-banners'
import { useT } from '@/lib/i18n/translate'
import { cn } from '@/lib/utils'

const GAP_PX = 16

/** Keeps the card above the terminal docked under the page. */
function useBottomOffset() {
  const [bottom, setBottom] = useState(GAP_PX)
  useLayoutEffect(() => {
    const main = document.getElementById('main-content')
    const content = main?.firstElementChild
    if (!main || !content) return
    const place = () => {
      // A page that scrolls as a whole has nothing docked under it.
      const isScrolling = main.scrollHeight > main.clientHeight
      const below = isScrolling
        ? 0
        : window.innerHeight - content.getBoundingClientRect().bottom
      setBottom(Math.max(0, below) + GAP_PX)
    }
    place()
    const observer = new ResizeObserver(place)
    observer.observe(main)
    observer.observe(content)
    return () => observer.disconnect()
  }, [])
  return bottom
}

/** Rewind's floating card, for when a more important strip has the header. */
export function RewindPromoCard({ onDismiss }: { onDismiss: () => void }) {
  const t = useT()
  const bottom = useBottomOffset()
  // The header hides the strip this renders from, so the card lives outside it.
  return createPortal(
    <div
      style={{ bottom }}
      className={cn(
        consoleBannerFloatingCardShellClassName(),
        // On the end side, where it covers no navigation.
        'start-auto end-4 animate-in fade-in slide-in-from-bottom-2 duration-300 motion-reduce:animate-none',
      )}
    >
      <Link
        to="/rewind"
        {...analyticsAttrs('rewind-banner-open')}
        className="group block focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-inset focus-visible:ring-ring"
      >
        <span className="flex h-[132px] items-center justify-center bg-[radial-gradient(70%_90%_at_50%_60%,rgba(253,54,110,0.22),transparent)]">
          <img
            src="/images/console/banners/rewind-2026.webp"
            alt=""
            width={804}
            height={244}
            className="h-auto w-[200px]"
          />
        </span>
        <span className="block p-4 pt-3 transition-colors group-hover:bg-white/[0.03]">
          <span className="block text-[15px] font-semibold text-[#fafafa]">
            {t('Appwrite Rewind 2026')}
          </span>
          <span className="mt-1 block text-[13px] leading-relaxed text-[#a8a8b3]">
            {t('Take a look back at your year on Appwrite.')}
          </span>
          <span className="mt-3 flex h-9 w-full items-center justify-center rounded-md bg-[#fd366e] text-[13px] font-medium text-white transition-colors group-hover:bg-[#fd366e]/90">
            {t('Open Rewind')}
          </span>
        </span>
      </Link>
      <button
        type="button"
        onClick={onDismiss}
        {...analyticsAttrs('rewind-banner-dismiss')}
        aria-label={t('Dismiss banner')}
        className="absolute end-2 top-2 flex size-7 cursor-pointer items-center justify-center rounded-md text-[#a8a8b3] transition-colors hover:bg-white/5 hover:text-[#fafafa] focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring"
      >
        <X className="size-4" aria-hidden />
      </button>
    </div>,
    document.body,
  )
}

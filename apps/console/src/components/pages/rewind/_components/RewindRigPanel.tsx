import { useState } from 'react'
import { SlidersHorizontal, X } from 'lucide-react'
import { RewindRigControls } from '@/components/global/providers/RewindRigControls'
import type { RewindSlideId } from '@/lib/rewind/types'

/**
 * Debug mode only: the rig sits beside the story, so the slide stays in full
 * view, and opens on the controls for the slide that is showing. On a phone it
 * covers the lower half instead.
 */
export function RewindRigPanel({ slide }: { slide: RewindSlideId }) {
  const [isOpen, setIsOpen] = useState(
    () => window.matchMedia('(min-width: 1024px)').matches,
  )

  if (!isOpen) {
    return (
      <button
        type="button"
        data-rewind-rig
        aria-label="Rewind data"
        onClick={() => setIsOpen(true)}
        className="absolute right-3 top-9 z-40 flex size-9 cursor-pointer items-center justify-center rounded-lg border border-[#2d2d31] bg-[#1d1d21] text-[#a8a8b3] hover:text-[#fafafa]"
      >
        <SlidersHorizontal className="size-4" aria-hidden />
      </button>
    )
  }

  return (
    <aside
      dir="ltr"
      data-rewind-rig
      data-analytics-track="false"
      aria-label="Rewind data"
      className="dark absolute inset-x-0 bottom-0 z-40 flex h-[50dvh] flex-col border-t border-border bg-popover text-foreground lg:static lg:h-full lg:w-[300px] lg:shrink-0 lg:border-l lg:border-t-0 lg:pt-7"
    >
      <div className="flex items-center gap-2 px-3 py-2 text-[13px] font-medium">
        <SlidersHorizontal className="size-3.5" aria-hidden />
        <span className="flex-1">Rewind data</span>
        <button
          type="button"
          aria-label="Close Rewind data"
          onClick={() => setIsOpen(false)}
          className="flex size-7 cursor-pointer items-center justify-center rounded-md text-muted-foreground hover:text-foreground"
        >
          <X className="size-4" aria-hidden />
        </button>
      </div>
      <div className="min-h-0 flex-1 overflow-y-auto border-t border-border pb-16">
        <RewindRigControls slide={slide} />
      </div>
    </aside>
  )
}

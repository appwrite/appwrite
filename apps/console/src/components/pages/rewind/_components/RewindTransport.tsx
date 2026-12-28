import {
  forwardRef,
  useImperativeHandle,
  useRef,
  type PointerEvent,
} from 'react'
import { ChevronLeft, ChevronRight, Pause, Play } from 'lucide-react'
import { Button } from '@/components/ui/button'
import { useT } from '@/lib/i18n/translate'

export interface RewindTransportHandle {
  /** Position in the story, 0 to 1. */
  setProgress: (progress: number) => void
}

interface RewindTransportProps {
  index: number
  count: number
  isPlaying: boolean
  isPhone: boolean
  onTogglePlay: () => void
  onSelect: (index: number) => void
}

/** The year as a scrubber: 365 ticks, one per day. */
export const RewindTransport = forwardRef<
  RewindTransportHandle,
  RewindTransportProps
>(function RewindTransport(
  { index, count, isPlaying, isPhone, onTogglePlay, onSelect },
  ref,
) {
  const t = useT()
  const fill = useRef<SVGSVGElement>(null)
  const head = useRef<HTMLSpanElement>(null)
  const track = useRef<HTMLDivElement>(null)
  const shown = useRef(-1)
  // A phone has no room for 365 ticks, so each one stands for a few days.
  const ticks = isPhone ? 73 : 365

  useImperativeHandle(ref, () => ({
    setProgress(progress) {
      const percent =
        Math.round(Math.min(1, Math.max(0, progress)) * 10_000) / 100
      if (percent === shown.current) return
      shown.current = percent
      if (fill.current) {
        fill.current.style.clipPath = `inset(0 ${100 - percent}% 0 0)`
      }
      if (head.current) head.current.style.left = `${percent}%`
    },
  }))

  const seek = (event: PointerEvent) => {
    const box = track.current?.getBoundingClientRect()
    if (!box) return
    const share = (event.clientX - box.left) / box.width
    const next = Math.round(Math.min(1, Math.max(0, share)) * (count - 1))
    if (next !== index) onSelect(next)
  }

  const line = (color: string, width: number) => (
    <line
      x1="0"
      y1="50%"
      x2="100%"
      y2="50%"
      stroke={color}
      strokeWidth={width}
      pathLength={ticks}
      strokeDasharray="0.36 0.64"
    />
  )

  return (
    <div
      dir="ltr"
      className="absolute inset-x-4 bottom-4 z-30 flex h-10 items-center gap-3 md:inset-x-[7.22%] md:bottom-8 md:h-9 md:gap-4"
    >
      <Button
        type="button"
        variant="outline"
        size="icon"
        className="hidden size-9 shrink-0 md:inline-flex"
        aria-label={isPlaying ? t('Pause') : t('Play')}
        onClick={onTogglePlay}
      >
        {isPlaying ? (
          <Pause className="size-4" aria-hidden />
        ) : (
          <Play className="size-4" aria-hidden />
        )}
      </Button>
      <div
        ref={track}
        role="slider"
        tabIndex={0}
        aria-label={t('Story position')}
        aria-valuemin={1}
        aria-valuemax={count}
        aria-valuenow={index + 1}
        className="relative h-7 min-w-0 flex-1 cursor-pointer touch-none rounded-sm outline-none focus-visible:ring-2 focus-visible:ring-ring"
        onPointerDown={(event) => {
          event.currentTarget.setPointerCapture(event.pointerId)
          seek(event)
        }}
        onPointerMove={(event) => {
          if (event.buttons) seek(event)
        }}
      >
        <svg className="absolute inset-0 size-full" aria-hidden>
          {line('#45454d', 10)}
        </svg>
        <svg
          ref={fill}
          className="absolute inset-0 size-full"
          style={{ clipPath: 'inset(0 100% 0 0)' }}
          aria-hidden
        >
          {line('#fd366e', 16)}
        </svg>
        <span
          ref={head}
          className="absolute inset-y-0 w-0.5 -translate-x-1/2 bg-white"
          aria-hidden
        />
      </div>
      <Button
        type="button"
        variant="outline"
        size="icon"
        className="size-10 shrink-0 md:size-9"
        aria-label={t('Previous')}
        disabled={index === 0}
        onClick={() => onSelect(index - 1)}
      >
        <ChevronLeft className="size-4" aria-hidden />
      </Button>
      <Button
        type="button"
        className="h-10 shrink-0 gap-1 bg-[#fafafa] px-5 text-[13px] text-[#19191c] hover:bg-white md:h-9"
        onClick={() => onSelect(index + 1)}
      >
        {t('Next')}
        <ChevronRight className="size-4" aria-hidden />
      </Button>
    </div>
  )
})

import { forwardRef, useImperativeHandle, useRef } from 'react'
import type { EngineFrame } from '@/lib/rewind/scene/engine'
import { countUp } from '@/lib/rewind/scene/highway'
import type { SlideLabel } from '@/lib/rewind/scene/slide-formation'
import { cn } from '@/lib/utils'

export interface RewindLabelsHandle {
  place: (frame: EngineFrame) => void
}

/** Distance from the point to the text. */
const GAP = 12
/** Text stops this far from the edge of the stage. */
const EDGE = 12

/** 0 for points the camera has left behind. */
const onStage = (x: number, width: number) =>
  Math.min(1, Math.max(0, Math.min(x, width - x) / 40 + 1))

const SHIFT: Record<
  SlideLabel['side'],
  (width: number, height: number) => [number, number]
> = {
  top: (width, height) => [-width / 2, -height - GAP],
  bottom: (width) => [-width / 2, GAP],
  left: (width, height) => [-width - GAP, -height / 2],
  right: (_, height) => [GAP, -height / 2],
  center: (width, height) => [-width / 2, -height / 2],
}

/** Text that rides on the 3D scene. Moved by the engine, outside React. */
export const RewindLabels = forwardRef<
  RewindLabelsHandle,
  { labels: SlideLabel[] }
>(function RewindLabels({ labels }, ref) {
  const nodes = useRef(new Map<string, HTMLDivElement>())
  const titles = useRef(new Map<string, HTMLParagraphElement>())

  useImperativeHandle(ref, () => ({
    place({ shown, anchors, floor }) {
      labels.forEach((label, index) => {
        const node = nodes.current.get(label.id)
        const point = anchors[label.anchor]
        if (!node) return
        const stage = node.parentElement?.clientWidth ?? 0

        const own = Math.min(
          1,
          Math.max(0, shown * 2.2 - 0.6 - (index / labels.length) * 0.6),
        )
        node.style.opacity = point
          ? String(
              own *
                point.visible *
                Math.min(1, point.progress * 2.5) *
                onStage(point.x, stage) *
                (label.look === 'sign' && stage < 768
                  ? onStage(point.y, floor - 30)
                  : 1),
            )
          : '0'
        if (!point) return
        const title = titles.current.get(label.id)
        if (title && label.percent !== undefined) {
          const text = `${countUp(label.percent, point.progress)}%`
          if (title.textContent !== text) title.textContent = text
        }
        const { offsetWidth: width, offsetHeight: height } = node
        const [dx, side] = SHIFT[label.side](width, height)
        // Signs sit on their pole.
        const dy = label.look === 'sign' ? side + GAP : side
        const limit = stage - width - EDGE
        const x = Math.max(EDGE, Math.min(limit, point.x + dx))
        node.style.transform = `translate(${x.toFixed(1)}px, ${(point.y + dy).toFixed(1)}px)`
        if (label.look === 'sign') {
          // Signs are part of the road, so they grow as the camera gets closer.
          node.style.transform += ` scale(${Math.min(stage < 768 ? 1.4 : 2.4, Math.max(1, point.scale)).toFixed(3)})`
        }
      })
    },
  }))

  return (
    <div className="pointer-events-none absolute inset-0 z-10 overflow-hidden">
      {labels.map((label) => (
        <div
          key={label.id}
          ref={(node) => {
            if (node) nodes.current.set(label.id, node)
            else nodes.current.delete(label.id)
          }}
          dir="auto"
          className={cn(
            'absolute left-0 top-0 whitespace-nowrap opacity-0 will-change-transform',
            (label.side === 'center' ||
              label.side === 'top' ||
              label.side === 'bottom') &&
              'text-center',
            label.side === 'left' && 'text-right',
            label.side === 'right' && 'text-left',
            label.look === 'chip' &&
              'rounded-md bg-[#19191c]/85 px-2 py-1 backdrop-blur-sm',
            label.look === 'sign' &&
              'origin-bottom rounded-md bg-[#fafafa] px-2.5 py-1',
          )}
        >
          <>
            <p
              ref={(node) => {
                if (node) titles.current.set(label.id, node)
                else titles.current.delete(label.id)
              }}
              className={cn(
                label.look === 'stat'
                  ? 'font-aeonik-pro text-[24px] font-medium leading-[28px] tracking-[-0.02em] text-[#fafafa] [@media(min-width:768px)_and_(min-height:560px)]:text-[32px] [@media(min-width:768px)_and_(min-height:560px)]:leading-[36px]'
                  : 'text-[13px] font-semibold leading-[18px] text-[#fafafa] max-[359px]:text-[11px]',
                label.look === 'axis' && 'font-normal text-[#a8a8b3]',
                label.look === 'hot' && 'text-[#fd366e]',
                label.look === 'sign' && 'text-[#19191c]',
                label.percent !== undefined && 'tabular-nums',
              )}
            >
              {label.title}
            </p>
            {label.detail ? (
              <p
                className={cn(
                  'text-[13px] leading-[18px] max-[359px]:text-[11px]',
                  label.look === 'sign' ? 'text-[#5b5b66]' : 'text-[#a8a8b3]',
                )}
              >
                {label.detail}
              </p>
            ) : null}
          </>
        </div>
      ))}
    </div>
  )
})

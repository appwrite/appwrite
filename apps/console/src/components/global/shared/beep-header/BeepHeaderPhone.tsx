import { lazy, Suspense, useEffect, useRef, useState } from 'react'
import {
  Tooltip,
  TooltipContent,
  TooltipTrigger,
} from '@/components/ui/tooltip'
import { analyticsAttrs } from '@/lib/analytics-actions'
import {
  BEEP_HEADER_BUZZ,
  beepHeaderRestingAngle,
} from '@/lib/console-banners/beep-header-promo'
import { useT } from '@/lib/i18n/translate'

const loadBeepInfo = () =>
  import('@/components/global/shared/beep-header/BeepInfo')
const BeepInfo = lazy(() =>
  loadBeepInfo().then((m) => ({ default: m.BeepInfo })),
)

/** Neighbours this many steps away on each side shake; a divider ends the group. */
const SHAKE_REACH = 2
const COLLAPSE_MS = 380

function canAnimate(): boolean {
  return (
    typeof Element.prototype.animate === 'function' &&
    !window.matchMedia('(prefers-reduced-motion: reduce)').matches
  )
}

function isShown(element: Element): boolean {
  return element.getClientRects().length > 0
}

/**
 * The header controls beside the phone, nearest first, with the side they
 * sit on as drawn (so it holds in right-to-left layouts too). Controls hidden
 * at this width are skipped; a divider ends the group, so the Upgrade button
 * and the account menu past it stay still.
 */
function findNeighbours(slot: HTMLElement) {
  const slotRect = slot.getBoundingClientRect()
  const neighbours: { element: HTMLElement; side: 1 | -1; distance: number }[] =
    []
  for (const next of [
    (element: Element) => element.previousElementSibling,
    (element: Element) => element.nextElementSibling,
  ]) {
    let element = next(slot)
    let distance = 0
    while (element instanceof HTMLElement && distance < SHAKE_REACH) {
      const rect = element.getBoundingClientRect()
      if (rect.width > 0) {
        if (rect.width < 4) break
        distance += 1
        neighbours.push({
          element,
          side: rect.left < slotRect.left ? -1 : 1,
          distance,
        })
      }
      element = next(element)
    }
  }
  return neighbours
}

/** One buzz: the phone wobbles, and the controls beside it take the knock. */
function pulse(
  slot: HTMLElement,
  body: HTMLElement | null,
  marks: SVGSVGElement | null,
) {
  body?.animate(
    [0, 11, -10, 9, -8, 6, -4, 2, 0].map((deg) => ({ rotate: `${deg}deg` })),
    { duration: BEEP_HEADER_BUZZ.pulseMs, easing: 'linear' },
  )
  marks?.animate(
    [
      { opacity: 0, scale: '0.9' },
      { opacity: 1, scale: '1', offset: 0.2 },
      { opacity: 1, scale: '1', offset: 0.7 },
      { opacity: 0, scale: '1.05' },
    ],
    { duration: BEEP_HEADER_BUZZ.pulseMs + 60, easing: 'ease-out' },
  )
  for (const { element, side, distance } of findNeighbours(slot)) {
    const reach = side * (distance === 1 ? 1.4 : 0.7)
    element.animate(
      [0, 1, -0.8, 0.55, -0.3, 0].map((step) => ({
        translate: `${(reach * step).toFixed(2)}px`,
      })),
      {
        duration: 300,
        delay: distance * 30,
        easing: 'ease-out',
        composite: 'add',
      },
    )
    if (distance !== 1) continue
    // The nearest icon rings like a bell, hanging from its top.
    element.querySelector('svg')?.animate(
      [0, 14, -12, 9, -6, 3, 0].map((deg) => ({
        rotate: `${side * deg}deg`,
        transformOrigin: '50% 15%',
      })),
      { duration: 420, delay: 30, easing: 'ease-out' },
    )
  }
}

/**
 * A tiny phone in the console header. Every few seconds it buzzes, tilts to a
 * new angle and shakes the icons beside it; after a handful of buzzes it
 * rests, and from then on buzzes only on hover. Clicking it opens the Beep
 * sheet. Loaded by `BeepHeaderPromo` only for people who will see it.
 */
export function BeepHeaderPhone({
  onShown,
  onDismiss,
}: {
  /** Called once, when the phone is first on screen. */
  onShown: () => void
  onDismiss: () => void
}) {
  const t = useT()
  const slotRef = useRef<HTMLDivElement>(null)
  const restRef = useRef<HTMLSpanElement>(null)
  const bodyRef = useRef<HTMLSpanElement>(null)
  const glowRef = useRef<HTMLSpanElement>(null)
  const pushRef = useRef<HTMLSpanElement>(null)
  const marksRef = useRef<SVGSVGElement>(null)
  const [sheetOpen, setSheetOpen] = useState(false)
  const [sheetRequested, setSheetRequested] = useState(false)
  const [collapsing, setCollapsing] = useState(false)
  // The phone holds still while its sheet is open.
  const heldRef = useRef(false)
  useEffect(() => {
    heldRef.current = sheetOpen || collapsing
  }, [sheetOpen, collapsing])

  // The header hides the phone on narrow widths; report it once it shows.
  const shownRef = useRef(false)
  useEffect(() => {
    const slot = slotRef.current
    if (!slot) return
    const sync = () => {
      if (shownRef.current || !isShown(slot)) return
      shownRef.current = true
      onShown()
    }
    sync()
    const observer = new ResizeObserver(sync)
    observer.observe(slot)
    return () => observer.disconnect()
  }, [onShown])

  // One buzz, played by the timer and on hover. It returns false when the
  // phone can't buzz now: held, off screen, or still in the last buzz.
  const buzzRef = useRef<() => boolean>(() => false)

  useEffect(() => {
    if (!canAnimate()) return
    const timers = new Set<number>()
    const later = (callback: () => void, ms: number) => {
      const timer = window.setTimeout(() => {
        timers.delete(timer)
        callback()
      }, ms)
      timers.add(timer)
    }
    let buzzes = 0
    let lastBuzz = -Infinity

    const buzz = () => {
      const slot = slotRef.current
      const now = performance.now()
      if (
        !slot ||
        heldRef.current ||
        !isShown(slot) ||
        now - lastBuzz < BEEP_HEADER_BUZZ.minGapMs
      ) {
        return false
      }
      lastBuzz = now
      if (restRef.current) {
        restRef.current.style.rotate = `${beepHeaderRestingAngle(buzzes)}deg`
      }
      buzzes += 1
      if (pushRef.current) pushRef.current.style.opacity = '1'
      glowRef.current?.animate(
        [
          { opacity: 0.4 },
          { opacity: 1, offset: 0.05 },
          { opacity: 1, offset: 0.55 },
          { opacity: 0.4 },
        ],
        { duration: 3100, easing: 'ease-out' },
      )
      pulse(slot, bodyRef.current, marksRef.current)
      later(
        () => pulse(slot, bodyRef.current, marksRef.current),
        BEEP_HEADER_BUZZ.pulseGapMs,
      )
      return true
    }
    buzzRef.current = buzz

    // The timer stops after a handful of buzzes; hovering always buzzes.
    let bursts = 0
    const burst = () => {
      // Skipped buzzes don't count: wait for a tab in view and a free phone.
      if (document.hidden || !buzz()) {
        later(burst, BEEP_HEADER_BUZZ.cycleMs)
        return
      }
      bursts += 1
      if (bursts < BEEP_HEADER_BUZZ.maxBursts) {
        later(burst, BEEP_HEADER_BUZZ.cycleMs)
      }
    }

    later(burst, BEEP_HEADER_BUZZ.firstMs)
    return () => {
      buzzRef.current = () => false
      for (const timer of timers) window.clearTimeout(timer)
    }
  }, [])

  const openSheet = () => {
    setSheetRequested(true)
    setSheetOpen(true)
  }

  const dismiss = () => {
    setSheetOpen(false)
    const slot = slotRef.current
    if (!slot || !canAnimate()) {
      onDismiss()
      return
    }
    setCollapsing(true)
    // Close the gap the slot leaves in the header row as it folds away.
    const gap = parseFloat(
      getComputedStyle(slot.parentElement ?? slot).columnGap,
    )
    slot
      .animate(
        [
          { width: '36px', marginInlineEnd: '0px', opacity: 1, scale: '1' },
          {
            width: '0px',
            marginInlineEnd: `${-(Number.isFinite(gap) ? gap : 0)}px`,
            opacity: 0,
            scale: '0.6',
          },
        ],
        {
          duration: COLLAPSE_MS,
          easing: 'cubic-bezier(0.4, 0, 0.2, 1)',
          fill: 'forwards',
        },
      )
      .finished.then(onDismiss, onDismiss)
  }

  return (
    <div ref={slotRef} className="hidden h-9 w-9 shrink-0 @[900px]:flex">
      <Tooltip>
        <TooltipTrigger asChild>
          <button
            type="button"
            aria-label={t('Get alerts on your phone')}
            onClick={openSheet}
            // Buzz under the pointer, and load the sheet so a click opens it
            // at once. A tap opens the sheet, so touch doesn't buzz.
            onPointerEnter={(event) => {
              void loadBeepInfo()
              if (event.pointerType !== 'touch') buzzRef.current()
            }}
            onFocus={() => void loadBeepInfo()}
            {...analyticsAttrs('beep-header-promo-phone')}
            className="relative flex h-9 w-9 cursor-pointer items-center justify-center rounded-md transition-colors hover:bg-accent focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring [&_*]:pointer-events-none"
          >
            <svg
              ref={marksRef}
              aria-hidden
              width="40"
              height="24"
              viewBox="0 0 40 24"
              fill="none"
              stroke="currentColor"
              strokeWidth="1.5"
              strokeLinecap="round"
              className="absolute left-1/2 top-1/2 -translate-x-1/2 -translate-y-1/2 text-muted-foreground opacity-0"
            >
              <path d="M8 8q-2.5 4 0 8" />
              <path d="M5 5.5q-4 6.5 0 13" />
              <path d="M32 8q2.5 4 0 8" />
              <path d="M35 5.5q4 6.5 0 13" />
            </svg>
            <span
              ref={restRef}
              aria-hidden
              className="block transition-[rotate] duration-500 ease-[cubic-bezier(0.2,0.9,0.2,1)]"
            >
              <span
                ref={bodyRef}
                className="relative block h-[22px] w-[12px] rounded-[3.5px] bg-[#0c0c0e] shadow-[0_0_0_1px_rgb(9_9_11/0.18)] dark:shadow-[0_0_0_1px_#3a3a41]"
              >
                <span className="absolute inset-[1px] overflow-hidden rounded-[2.5px] bg-[#16161a]">
                  <span
                    ref={glowRef}
                    className="absolute inset-0 bg-[radial-gradient(circle_at_15%_90%,rgb(253_54_110/0.9),transparent_65%),radial-gradient(circle_at_90%_10%,rgb(139_92_246/0.7),transparent_60%)] opacity-40"
                  />
                  <span className="absolute left-1/2 top-[1px] h-[1.2px] w-[4px] -translate-x-1/2 rounded-full bg-black" />
                  <span
                    ref={pushRef}
                    className="absolute inset-x-[1.5px] top-[5px] flex h-[3px] items-center rounded-[1px] bg-white/95 ps-[0.75px] opacity-0 transition-opacity duration-300"
                  >
                    <span className="size-[1.5px] rounded-full bg-[#fd366e]" />
                  </span>
                </span>
              </span>
            </span>
          </button>
        </TooltipTrigger>
        <TooltipContent>
          <p>Appwrite Beep</p>
        </TooltipContent>
      </Tooltip>

      {sheetRequested ? (
        <Suspense fallback={null}>
          <BeepInfo
            open={sheetOpen}
            onOpenChange={setSheetOpen}
            onDismiss={dismiss}
          />
        </Suspense>
      ) : null}
    </div>
  )
}

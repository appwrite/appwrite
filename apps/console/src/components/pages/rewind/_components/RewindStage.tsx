import {
  useCallback,
  useEffect,
  useLayoutEffect,
  useMemo,
  useRef,
  useState,
  type PointerEvent,
  type ReactNode,
} from 'react'
import { AnimatePresence, motion } from 'motion/react'
import { useInitLowPowerAnimationDecision } from '@/lib/init/use-init-low-power-animations'
import { useI18n } from '@/lib/i18n'
import { useT } from '@/lib/i18n/translate'
import {
  buildCard,
  buildRing,
  getCardStampIds,
  getEarnedStamps,
} from '@/lib/rewind/card'
import {
  CARD_LAYOUTS,
  cardRingSlot,
  paintFlatRing,
  renderCardImage,
  SHARED_CARD,
  type CardLayout,
} from '@/lib/rewind/card-canvas'
import { REWIND_EVENTS, type RewindTrack } from '@/lib/rewind/analytics'
import { createRewindDates } from '@/lib/rewind/dates'
import type { EngineFrame, StageRect } from '@/lib/rewind/scene/engine'
import { readPlan } from '@/lib/rewind/plan'
import { getSlideScene } from '@/lib/rewind/scene/slide-formation'
import { buildStory, GOALS, type RewindSlide } from '@/lib/rewind/story'
import { resolveTier } from '@/lib/rewind/tier'
import type {
  RewindChoices,
  RewindData,
  RewindGoalId,
  RewindSlideId,
} from '@/lib/rewind/types'
import { cn } from '@/lib/utils'
import { canUseWebGL } from '@/lib/webgl'
import { RewindCardActions } from './RewindCardActions'
import { RewindCardLayer, UPGRADE_WIPE, type CardExit } from './RewindCardLayer'
import { RewindLabels, type RewindLabelsHandle } from './RewindLabels'
import { RewindStart, type RewindNewProject } from './RewindStart'
import { RewindStory } from './RewindStory'
import { RewindTransport, type RewindTransportHandle } from './RewindTransport'
import { useLetterFont, useRewindEngine } from './use-rewind-engine'

const SLIDE_SECONDS = 8.5
/** Long enough to see what the pick changed. */
const PICKED_SECONDS = 3.2
const PHONE_WIDTH = 768

const DEFAULT_CHOICES: RewindChoices = {
  goal: null,
  app: 'mobile',
  framework: '',
  stamps: null,
  // A project name can give away work in progress, so it starts off the image.
  show: {
    name: true,
    project: false,
    numbers: true,
    stack: true,
    stamps: true,
  },
  format: 'card',
}

/** Slides that stand in for each other, so new data never loses the place. */
const CHAPTERS: Partial<Record<RewindSlideId, string>> = {
  arrival: 'joined',
  tenure: 'joined',
  days: 'year',
  quest: 'year',
  blueprint: 'year',
}
const chapterOf = (id: RewindSlideId) => CHAPTERS[id] ?? id

/** An opening slide with no words, for guests and while data loads. */
const EMPTY_STORY: RewindSlide[] = [
  { id: 'opening', headline: '', waits: true },
]

const EMPTY_DATA: RewindData = {
  id: '',
  name: '',
  today: new Date(),
  joined: new Date(),
  consoleDays: null,
  isTeam: false,
  isPaid: false,
  hasTeammates: false,
  home: null,
  sessionCountries: [],
  agent: null,
  cli: null,
  project: null,
  ships: { days: [], isRecent: false, isShared: false },
  initTicket: false,
  passkey: false,
  phone: false,
}

/** The card and where it sits on the stage. */
function cardBox(
  width: number,
  height: number,
  isPhone: boolean,
  { width: CARD_WIDTH, height: CARD_HEIGHT }: CardLayout,
  /** One more button under the card. */
  hasExtra: boolean,
): StageRect {
  if (isPhone) {
    // Leaves room for the shapes, switches, stamps, the hint and the buttons.
    const below = hasExtra ? 414 : 362
    const cardWidth = Math.min(
      width - 32,
      ((height - below) * CARD_WIDTH) / CARD_HEIGHT,
    )
    const cardHeight = (cardWidth * CARD_HEIGHT) / CARD_WIDTH
    return {
      x: (width - cardWidth) / 2,
      // Clear of the string lights the header wears in December.
      y: 28 + Math.max(0, height - below - cardHeight) / 2,
      width: cardWidth,
      height: cardHeight,
    }
  }
  const cardWidth = Math.min(
    width * 0.4,
    ((height - 80) * CARD_WIDTH) / CARD_HEIGHT,
    756,
  )
  const cardHeight = (cardWidth * CARD_HEIGHT) / CARD_WIDTH
  return {
    x: width * 0.0722 + Math.max(0, (width * 0.42 - cardWidth) / 2 - 24),
    y: (height - cardHeight) / 2,
    width: cardWidth,
    height: cardHeight,
  }
}

interface RewindStageProps {
  data: RewindData | null
  /** Some of the data is still on its way. */
  isLoading: boolean
  canAutoplay: boolean
  /** Shown on the opening while there is no data to tell a story with. */
  intro: ReactNode
  onCreateProject: (
    project: RewindNewProject,
    choices: RewindChoices,
  ) => Promise<void>
  onOpenProject: () => void
  onOpenGoal: (goal: RewindGoalId) => void
  onSlideChange?: (id: RewindSlideId) => void
  onTrack: RewindTrack
}

export function RewindStage({
  data,
  isLoading,
  canAutoplay,
  intro,
  onCreateProject,
  onOpenProject,
  onOpenGoal,
  onSlideChange,
  onTrack,
}: RewindStageProps) {
  const t = useT()
  const { language } = useI18n()
  const { prefersReducedMotion: isCalm, enabled: isLowPower } =
    useInitLowPowerAnimationDecision()
  const [hasWebGL] = useState(canUseWebGL)
  const letterFont = useLetterFont()
  const stage = useRef<HTMLDivElement>(null)
  const canvas = useRef<HTMLCanvasElement>(null)
  const confetti = useRef<HTMLCanvasElement>(null)
  const labelLayers = useRef(new Map<RewindSlideId, RewindLabelsHandle>())
  const transport = useRef<RewindTransportHandle>(null)
  const [size, setSize] = useState({ width: 0, height: 0 })
  /** A phone on its side: the words go next to the art. */
  const isSideways =
    size.height > 0 && size.height < 460 && size.width > size.height * 1.25
  const isPhone = size.width > 0 && (size.width < PHONE_WIDTH || isSideways)

  const [choices, setChoices] = useState<RewindChoices>(() => {
    const plan = readPlan()
    return plan
      ? { ...DEFAULT_CHOICES, app: plan.app, framework: plan.framework }
      : DEFAULT_CHOICES
  })
  const [position, setPosition] = useState({
    chapter: 'opening',
    index: 0,
  })
  const [isPlaying, setIsPlaying] = useState(false)
  /** Changing the shape of the card skips its entrance. */
  const [hasSwapped, setHasSwapped] = useState(false)
  /** The new finish wipes over the card they had. */
  const [isUpgrading, setIsUpgrading] = useState(false)

  const dates = useMemo(() => createRewindDates(language), [language])
  const story = useMemo(
    () =>
      data ? buildStory({ data, choices, t, dates, language }) : EMPTY_STORY,
    [data, choices, t, dates, language],
  )
  const found = story.findIndex(
    (slide) => chapterOf(slide.id) === position.chapter,
  )
  const index = found >= 0 ? found : Math.min(position.index, story.length - 1)
  const slide = story[index]

  useEffect(() => onSlideChange?.(slide.id), [onSlideChange, slide.id])

  const tier = data ? resolveTier(data) : null
  const track = useCallback<RewindTrack>(
    (event, props) => onTrack(event, { card: tier, ...props }),
    [onTrack, tier],
  )
  const seen = useRef(new Set<RewindSlideId>())
  const hasSkipped = useRef(false)
  const hasReported = useRef({ start: false, finish: false })
  useEffect(() => {
    if (!tier) return
    const reported = hasReported.current
    if (slide.id !== 'opening' && !hasSkipped.current && !reported.start) {
      reported.start = true
      track(REWIND_EVENTS.started)
    }
    hasSkipped.current = false
    if (!seen.current.has(slide.id)) {
      seen.current.add(slide.id)
      if (index > 0) {
        track(REWIND_EVENTS.slideViewed, { slide: slide.id, step: index })
      }
    }
    if (slide.id !== 'card' || reported.finish) return
    const chapters = new Set([...seen.current].map(chapterOf))
    if (story.every(({ id }) => chapters.has(chapterOf(id)))) {
      reported.finish = true
      track(REWIND_EVENTS.finished)
    }
  }, [tier, track, story, slide.id, index])

  /** Slides that wait for a pick play on once there is one. */
  const [isPicked, setIsPicked] = useState(false)
  const elapsed = useRef(0)
  const choose = useCallback(
    (update: Partial<RewindChoices>) => {
      setChoices((current) => ({ ...current, ...update }))
      setIsPicked(update.goal !== null)
      elapsed.current = 0
      if (update.format) setHasSwapped(true)
      if (update.goal) track(REWIND_EVENTS.goalPicked, { goal: update.goal })
    },
    [track],
  )

  useLayoutEffect(() => {
    const node = stage.current
    if (!node) return
    const measure = () =>
      setSize({ width: node.clientWidth, height: node.clientHeight })
    measure()
    const observer = new ResizeObserver(measure)
    observer.observe(node)
    return () => observer.disconnect()
  }, [])

  const scene = useMemo(
    () =>
      letterFont
        ? getSlideScene(slide.id, {
            data: data ?? EMPTY_DATA,
            choices,
            t,
            dates,
            language,
            letterFont,
          })
        : null,
    [slide.id, data, choices, t, dates, language, letterFont],
  )
  const labels = useMemo(
    () =>
      (scene?.labels(isPhone) ?? []).filter(
        (label) => !isPhone || !label.wideOnly,
      ),
    [scene, isPhone],
  )

  const isCard = slide.id === 'card'
  const isStart = slide.id === 'start'
  const hasCard = isCard || isStart
  const isNew = data?.project?.isNew === true
  /** A card that takes the place of another one never leaves the ring alone. */
  const wasCard = useRef(false)
  useEffect(() => {
    wasCard.current = hasCard && data !== null
  }, [hasCard, data])
  const isInstant = hasSwapped || wasCard.current
  const backExit: CardExit = isUpgrading
    ? 'wipe'
    : hasCard && !hasSwapped
      ? 'cover'
      : 'fade'
  const goal = GOALS.find((entry) => entry.id === choices.goal)
  const layout = CARD_LAYOUTS[choices.format]
  const hasExtra = !data?.project || isNew || goal !== undefined
  const box = useMemo(
    () =>
      cardBox(
        size.width,
        size.height,
        isPhone && !isSideways,
        layout,
        hasExtra,
      ),
    [size.width, size.height, isPhone, isSideways, layout, hasExtra],
  )

  const earned = useMemo(
    () => (data ? getEarnedStamps(data, choices, t) : []),
    [data, choices, t],
  )
  const card = useMemo(
    () => (data ? buildCard({ data, choices, t, language }) : null),
    [data, choices, t, language],
  )
  const slot = useMemo(() => {
    if (!hasCard || !card) return null
    const scale = box.width / CARD_LAYOUTS[card.format].width
    const { x, y, size: side } = cardRingSlot(card)
    return {
      x: box.x + x * scale,
      y: box.y + y * scale,
      width: side * scale,
      height: side * scale,
    }
  }, [hasCard, card, box])

  const slideId = slide.id
  /** Words sit right above the controls on phones, and the art fills the rest. */
  const phoneBottom = 84
  const words = useRef<HTMLElement | null>(null)
  const holdWords = useCallback((node: HTMLElement | null) => {
    // The words that leave are let go after the next ones are here.
    if (node) words.current = node
  }, [])
  const readFloor = (): [number, number?] =>
    isSideways
      ? [size.height - 78, size.width * 0.46]
      : [(words.current?.offsetTop ?? size.height * 0.54) - 18]
  const place = useCallback(
    (frame: EngineFrame) => labelLayers.current.get(slideId)?.place(frame),
    [slideId],
  )
  const { engine, still, isFlat } = useRewindEngine({
    canvas,
    confetti,
    scene,
    // The card stays put between these two, unless it was just upgraded.
    sceneId: isStart && isNew ? 'card' : slideId,
    size,
    isPhone,
    isCalm,
    isLite: isLowPower || isPhone,
    isEnabled: hasWebGL && size.width > 0,
    slot,
    readFloor,
    onFrame: place,
  })

  // Moving through the story -------------------------------------------------

  const go = useCallback(
    (next: number) => {
      const target = Math.min(story.length - 1, Math.max(0, next))
      setPosition({ chapter: chapterOf(story[target].id), index: target })
    },
    [story],
  )
  const count = story.length
  const waits = slide.waits && !isPicked
  // Picking an app often comes with picking a framework, so that takes longer.
  const seconds =
    slideId === 'quest' && isPicked ? PICKED_SECONDS : SLIDE_SECONDS
  const shownProgress = useRef(0)
  useEffect(() => {
    elapsed.current = 0
    setHasSwapped(false)
    setIsUpgrading(false)
    setIsPicked(false)
  }, [slideId])
  useEffect(() => {
    let raf = 0
    let last = performance.now()
    const tick = (now: number) => {
      const delta = Math.min(0.1, (now - last) / 1000)
      last = now
      if (isPlaying && !waits) {
        elapsed.current += delta
        if (elapsed.current >= seconds) {
          go(index + 1)
          return
        }
      }
      const target =
        (index + Math.min(1, elapsed.current / seconds)) /
        Math.max(1, count - 1)
      shownProgress.current +=
        (target - shownProgress.current) * Math.min(1, delta * 5)
      transport.current?.setProgress(shownProgress.current)
      raf = requestAnimationFrame(tick)
    }
    raf = requestAnimationFrame(tick)
    return () => cancelAnimationFrame(raf)
  }, [isPlaying, waits, seconds, index, count, go])

  const play = () => {
    setIsPlaying(canAutoplay)
    go(1)
  }

  useEffect(() => {
    if (!data) return
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.metaKey || event.ctrlKey || event.altKey) return
      const target = event.target as HTMLElement | null
      if (
        target?.closest(
          'input, textarea, select, [contenteditable], [role=dialog], [role=menu], [data-rewind-rig]',
        )
      ) {
        return
      }
      if (event.key === 'ArrowRight') go(index + 1)
      else if (event.key === 'ArrowLeft') go(index - 1)
      else if (event.key === ' ' && !target?.closest('button, a')) {
        setIsPlaying((current) => !current)
      } else return
      event.preventDefault()
    }
    window.addEventListener('keydown', onKeyDown)
    return () => window.removeEventListener('keydown', onKeyDown)
  }, [data, go, index])

  // Pointer ------------------------------------------------------------------

  const local = (event: PointerEvent) => {
    const rect = stage.current?.getBoundingClientRect()
    return [
      event.clientX - (rect?.left ?? 0),
      event.clientY - (rect?.top ?? 0),
    ] as const
  }

  // Card ---------------------------------------------------------------------

  const hasMarks = choices.show.numbers
  const ring = useMemo(
    () => (data ? buildRing(data, hasMarks) : null),
    [data, hasMarks],
  )
  const paintRing = useMemo(
    () =>
      isFlat && ring && card
        ? (context: CanvasRenderingContext2D) =>
            paintFlatRing(context, ring, card)
        : undefined,
    [isFlat, ring, card],
  )
  const renderImage = async () => {
    if (!card) throw new Error('No card to draw')
    return renderCardImage(card, still, paintRing)
  }
  // Links always show the wide card, whichever shape they picked to keep.
  const sharedCard = useMemo(
    () =>
      data && isCard
        ? buildCard({
            data,
            choices: { ...choices, format: 'landscape' },
            t,
            language,
          })
        : null,
    [data, isCard, choices, t, language],
  )
  const renderSharedCard = async () => {
    if (!sharedCard) throw new Error('No card to draw')
    return renderCardImage(
      sharedCard,
      still,
      isFlat && ring
        ? (context) => paintFlatRing(context, ring, sharedCard)
        : undefined,
      SHARED_CARD.width,
    )
  }

  const hasTransport = data !== null && index > 0 && !hasCard

  return (
    <div
      ref={stage}
      data-analytics-track="false"
      className="dark relative isolate min-h-0 min-w-0 flex-1 select-none overflow-hidden bg-[#19191c] text-[#fafafa]"
      onPointerMove={(event) => engine?.pointerMove(...local(event))}
      onPointerLeave={() => engine?.pointerLeave()}
      onPointerUp={() => engine?.pointerUp()}
    >
      <AnimatePresence custom={backExit}>
        {hasCard && card ? (
          <RewindCardLayer
            key={`back-${card.format}-${card.tone}`}
            isUpgrade={isUpgrading}
            layer="back"
            card={card}
            rect={box}
            isCalm={isCalm}
            isInstant={isInstant}
            paintRing={paintRing}
          />
        ) : null}
      </AnimatePresence>
      <canvas
        ref={canvas}
        className="absolute inset-0 z-[1] size-full touch-pan-y"
        onPointerDown={(event) => {
          event.currentTarget.setPointerCapture(event.pointerId)
          engine?.pointerDown(...local(event))
        }}
        aria-hidden
      />
      <AnimatePresence>
        <motion.div
          key={slideId}
          exit={{ opacity: 0, transition: { duration: 0.25 } }}
          className="pointer-events-none absolute inset-0 z-10"
        >
          <RewindLabels
            ref={(handle) => {
              if (handle) labelLayers.current.set(slideId, handle)
              else labelLayers.current.delete(slideId)
            }}
            labels={labels}
          />
        </motion.div>
      </AnimatePresence>
      <AnimatePresence custom={isUpgrading ? 'wipe' : 'fade'}>
        {hasCard && card ? (
          <RewindCardLayer
            key={`front-${card.format}-${card.tone}`}
            isUpgrade={isUpgrading}
            layer="front"
            card={card}
            rect={box}
            isCalm={isCalm}
            isInstant={isInstant}
          />
        ) : null}
        {isUpgrading && !isCalm ? (
          <motion.div
            key="wipe"
            aria-hidden
            className="pointer-events-none absolute z-[21] w-[3px] -translate-x-1/2 rounded-full bg-[#fd366e] shadow-[0_0_28px_6px_rgba(253,54,110,0.65)]"
            style={{ top: box.y - 14, height: box.height + 28 }}
            initial={{ left: box.x, opacity: 0 }}
            animate={{ left: box.x + box.width, opacity: [0, 1, 1, 0] }}
            transition={{
              left: UPGRADE_WIPE,
              opacity: {
                duration: UPGRADE_WIPE.duration + UPGRADE_WIPE.delay + 0.2,
                times: [0, 0.15, 0.85, 1],
              },
            }}
          />
        ) : null}
        {data && isStart ? (
          <RewindStart
            key="start"
            slide={slide}
            isSettled={wasCard.current}
            isDone={isNew}
            onCreate={async (project) => {
              await onCreateProject(project, choices)
              track(REWIND_EVENTS.projectCreated, {
                app: choices.app,
                // Left out until they pick one.
                framework: choices.framework || undefined,
              })
              setIsUpgrading(true)
            }}
            onContinue={() => go(index + 1)}
            isPhone={isPhone}
            isSideways={isSideways}
            isCalm={isCalm}
            card={box}
          />
        ) : null}
        {data && !hasCard ? (
          <RewindStory
            key={`story-${slideId}`}
            slide={slide}
            data={data}
            choices={choices}
            onChoose={choose}
            onPlay={play}
            onSkip={() => {
              hasSkipped.current = true
              track(REWIND_EVENTS.skipped)
              go(count - 1)
            }}
            isPhone={isPhone}
            isSideways={isSideways}
            isCalm={isCalm}
            phoneBottom={phoneBottom}
            ref={holdWords}
          />
        ) : null}
        {data && sharedCard ? (
          <RewindCardActions
            key="actions"
            headline={slide.headline}
            earned={earned}
            picked={getCardStampIds(earned, choices)}
            isLoading={isLoading}
            choices={choices}
            hasProject={data.project !== null}
            onChoose={choose}
            renderImage={renderImage}
            sharedCard={sharedCard}
            renderSharedCard={renderSharedCard}
            onTrack={track}
            onReplay={() => {
              setIsPlaying(false)
              go(0)
            }}
            onCreateProject={data.project ? null : () => go(index - 1)}
            goal={
              isNew
                ? { label: t('Open project'), onOpen: onOpenProject }
                : goal && data.project
                  ? { label: t(goal.label), onOpen: () => onOpenGoal(goal.id) }
                  : null
            }
            isPhone={isPhone}
            isSideways={isSideways}
            isCalm={isCalm}
            card={box}
          />
        ) : null}
        {data ? null : (
          <motion.div
            key="intro"
            initial={{ opacity: 0 }}
            animate={{ opacity: 1 }}
            exit={{ opacity: 0 }}
            transition={{ duration: 0.4 }}
            className={cn(
              'absolute z-20',
              isSideways
                ? 'inset-y-0 left-5 flex w-[42%] flex-col justify-center'
                : isPhone
                  ? 'inset-x-5'
                  : 'left-[7.22%] top-[64%] max-w-[76%]',
            )}
            ref={holdWords}
            style={isPhone && !isSideways ? { top: '54%' } : undefined}
          >
            {intro}
          </motion.div>
        )}
      </AnimatePresence>
      <AnimatePresence>
        {hasTransport ? (
          <motion.div
            key="transport"
            initial={{ opacity: 0 }}
            animate={{ opacity: 1 }}
            exit={{ opacity: 0 }}
            transition={{ duration: 0.4 }}
          >
            <RewindTransport
              ref={transport}
              index={index}
              count={count}
              isPlaying={isPlaying}
              isPhone={isPhone}
              onTogglePlay={() => setIsPlaying((current) => !current)}
              onSelect={go}
            />
          </motion.div>
        ) : null}
      </AnimatePresence>
      <canvas
        ref={confetti}
        className="pointer-events-none absolute inset-0 z-30 size-full"
        aria-hidden
      />
    </div>
  )
}

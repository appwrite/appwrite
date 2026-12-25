import { useEffect, useRef, useState } from 'react'
import { motion, type Variants } from 'motion/react'
import type { RewindCard } from '@/lib/rewind/card'
import {
  CARD_LAYOUTS,
  loadCardFonts,
  paintCardBack,
  paintCardFront,
} from '@/lib/rewind/card-canvas'
import type { StageRect } from '@/lib/rewind/scene/engine'

interface RewindCardLayerProps {
  card: RewindCard
  rect: StageRect
  /** The 3D ring and the confetti are drawn between the back and the front. */
  layer: 'back' | 'front'
  isCalm: boolean
  /** Skips the entrance when a card was there already. */
  isInstant: boolean
  /** Wipes over the card before it, which goes away the same way. */
  isUpgrade: boolean
  /** Stands in for the ring when WebGL is off. */
  paintRing?: (context: CanvasRenderingContext2D) => void
}

/** The edge between the old finish and the new one. */
export const UPGRADE_WIPE = {
  duration: 1.15,
  delay: 0.2,
  ease: [0.65, 0, 0.35, 1],
} as const

/** How a card goes: wiped away, covered by the next one, or faded out. */
export type CardExit = 'wipe' | 'cover' | 'fade'

const LEAVE: Variants = {
  leave: (exit: CardExit) => {
    if (exit === 'wipe') {
      return {
        clipPath: 'inset(0% 0% 0% 100%)',
        // Just behind, so the stage never shows between the two.
        transition: { ...UPGRADE_WIPE, delay: UPGRADE_WIPE.delay + 0.03 },
      }
    }
    return exit === 'cover'
      ? { opacity: 0, transition: { duration: 0.01, delay: 0.36 } }
      : { opacity: 0, transition: { duration: 0.3 } }
  },
}

/** The card on screen, painted by the same code as the downloaded image. */
export function RewindCardLayer({
  card,
  rect,
  layer,
  isCalm,
  isInstant,
  isUpgrade,
  paintRing,
}: RewindCardLayerProps) {
  const canvas = useRef<HTMLCanvasElement>(null)
  const [hasFonts, setHasFonts] = useState(false)

  useEffect(() => {
    let isMounted = true
    void loadCardFonts().then(() => {
      if (isMounted) setHasFonts(true)
    })
    return () => {
      isMounted = false
    }
  }, [])

  const isBack = layer === 'back'
  useEffect(() => {
    const node = canvas.current
    const context = node?.getContext('2d')
    if (!node || !context) return
    const ratio = Math.max(2, window.devicePixelRatio || 1)
    node.width = Math.round(rect.width * ratio)
    node.height = Math.round(rect.height * ratio)
    const { width, height } = CARD_LAYOUTS[card.format]
    context.setTransform(node.width / width, 0, 0, node.height / height, 0, 0)
    context.clearRect(0, 0, width, height)
    if (isBack) {
      paintCardBack(context, card, { isRounded: true })
      paintRing?.(context)
    } else {
      paintCardFront(context, card)
    }
  }, [card, rect.width, rect.height, isBack, hasFonts, paintRing])

  const isStill = isCalm || isInstant
  return (
    <motion.canvas
      ref={canvas}
      role={isBack ? undefined : 'img'}
      aria-hidden={isBack || undefined}
      aria-label={
        isBack
          ? undefined
          : [
              card.name,
              card.tierLabel,
              card.tagline,
              card.since,
              card.project,
              ...card.stats.map(({ value, label }) => `${value} ${label}`),
              ...card.products.rows.map(({ label, percent }) =>
                percent === null ? label : `${label} ${percent}%`,
              ),
              ...card.stamps.map(({ name }) => name),
            ]
              .filter(Boolean)
              .join('. ')
      }
      className="pointer-events-none absolute"
      style={{
        left: rect.x,
        top: rect.y,
        width: rect.width,
        height: rect.height,
        zIndex: isBack ? 0 : 20,
      }}
      variants={LEAVE}
      initial={
        isUpgrade && !isCalm
          ? { clipPath: 'inset(0% 100% 0% 0%)' }
          : isStill
            ? { opacity: 0 }
            : { opacity: 0, scale: 0.9, rotateZ: -2.5 }
      }
      animate={{
        opacity: 1,
        scale: 1,
        rotateZ: 0,
        clipPath: 'inset(0% 0% 0% 0%)',
      }}
      exit="leave"
      transition={{
        clipPath: UPGRADE_WIPE,
        // The front rides on the back, so a card never shows up blank.
        duration: isInstant ? 0.35 : 0.9,
        delay: isStill ? 0 : 0.7,
        ease: [0.16, 1, 0.3, 1],
      }}
    />
  )
}

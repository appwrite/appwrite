import { useCallback, useEffect, useRef, useState, type RefObject } from 'react'
import {
  RewindEngine,
  type EngineFrame,
  type StageRect,
} from '@/lib/rewind/scene/engine'
import { loadLetterFont } from '@/lib/rewind/scene/formations'
import type { SlideScene } from '@/lib/rewind/scene/slide-formation'
import type { RewindSlideId } from '@/lib/rewind/types'

interface RewindEngineInput {
  canvas: RefObject<HTMLCanvasElement | null>
  confetti: RefObject<HTMLCanvasElement | null>
  /** Null until the numerals font is ready. */
  scene: SlideScene | null
  /** The same one again only moves what changed. */
  sceneId: RewindSlideId
  size: { width: number; height: number }
  isPhone: boolean
  isCalm: boolean
  isLite: boolean
  isEnabled: boolean
  slot: StageRect | null
  /** Where the words start on phones. */
  readFloor: () => [floor: number, left?: number]
  onFrame: (frame: EngineFrame) => void
}

/** The heavy display font that shapes the opening numerals. */
export function useLetterFont(): string | null {
  const [font, setFont] = useState<string | null>(null)
  useEffect(() => {
    let isMounted = true
    void loadLetterFont().then((name) => {
      if (isMounted) setFont(name)
    })
    return () => {
      isMounted = false
    }
  }, [])
  return font
}

/** Runs the 3D scene and tells it when a slide or its data changes. */
export function useRewindEngine({
  canvas,
  confetti,
  scene,
  sceneId,
  size,
  isPhone,
  isCalm,
  isLite,
  isEnabled,
  slot,
  readFloor,
  onFrame,
}: RewindEngineInput) {
  const [engine, setEngine] = useState<RewindEngine | null>(null)
  const [hasFailed, setHasFailed] = useState(false)
  const shownSlide = useRef<RewindSlideId | null>(null)
  const frame = useRef(onFrame)
  frame.current = onFrame
  const latest = useRef({ scene, slot, readFloor })
  latest.current = { scene, slot, readFloor }

  useEffect(() => {
    if (!isEnabled || !canvas.current) return
    let next: RewindEngine
    try {
      next = new RewindEngine({
        canvas: canvas.current,
        confetti: confetti.current,
        calm: isCalm,
        lite: isLite,
        onFrame: (value) => frame.current(value),
      })
    } catch {
      setHasFailed(true)
      return
    }
    shownSlide.current = null
    setEngine(next)
    return () => {
      setEngine(null)
      next.dispose()
    }
  }, [canvas, confetti, isEnabled, isCalm, isLite])

  // On a slide change `show` takes the slot, or the old shape would jump there
  // first. On the card itself it moves with the shape that was picked.
  const place = slot && [slot.x, slot.y, slot.width].join()
  useEffect(() => {
    const box = shownSlide.current === sceneId ? latest.current.slot : undefined
    engine?.resize(size.width, size.height, isPhone, box)
  }, [engine, size.width, size.height, isPhone, place, sceneId])

  const signature = scene?.signature
  // The art takes the shape of the room it has on phones.
  const room = isPhone ? `${size.width} ${size.height}` : ''
  useEffect(() => {
    const { scene: next, slot: box } = latest.current
    if (!engine || !next || signature === undefined) return
    engine.show(
      next.build({
        phone: isPhone,
        lite: isLite,
        tall: engine.setFloor(...latest.current.readFloor()),
      }),
      shownSlide.current === sceneId ? 'tweak' : 'travel',
      box,
    )
    shownSlide.current = sceneId
  }, [engine, signature, sceneId, isPhone, isLite, room])

  const still = useCallback(
    (pixels: number) =>
      engine && latest.current.scene
        ? engine.still(
            latest.current.scene.build({ phone: false, tall: 1, lite: false }),
            pixels,
          )
        : null,
    [engine],
  )

  return { engine, still, isFlat: hasFailed || !isEnabled }
}

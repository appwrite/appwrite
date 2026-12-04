'use client'

import {
  forwardRef,
  useEffect,
  useImperativeHandle,
  useRef,
  type RefObject,
} from 'react'

/** One dot every 18px, as in the dotted hero background this is drawn over. */
const PITCH = 18
/** A front slows as it spreads and dies out at its reach, in CSS pixels. */
const FRONT_REACH = 940
const PULSE_REACH = 560
/** Seconds a front takes to cover the first 63% of its reach. */
const FRONT_SLOWING = 0.9
/** How uneven a front's edge is, in CSS pixels. */
const FRONT_RAGGEDNESS = 120
/** Seconds a dot takes to reach full heat as a front crosses it; it cools over the next few. */
const FRONT_GLOW = 0.05
/** Seconds until a front has all but stopped and its last dots have cooled. */
const FRONT_LIFETIME = FRONT_SLOWING * 3.5 + FRONT_GLOW * 8
/** Rust reaches every dot this close to where it started, and none past the outer radius. */
const RUST_INNER_RADIUS = 150
const RUST_OUTER_RADIUS = 780
/** A dot glows within this distance of the pointer. */
const POINTER_RADIUS = 130
/** Shades between settled rust and a dot at full heat. */
const HEAT_STEPS = 12
/** The mask fades the grid out by this share of the hero's height. */
const VISIBLE_HEIGHT = 0.72

export type RustDotFieldHandle = {
  /** Sends a front of heat across the grid from a point in the viewport. */
  pulse: (clientX: number, clientY: number, strength?: number) => void
}

type Front = {
  x: number
  y: number
  startedAt: number
  strength: number
  reach: number
  /** Whether the dots it crosses stay rusted. */
  oxidizes: boolean
}

type Rgb = [number, number, number]

function clamp01(value: number): number {
  return value < 0 ? 0 : value > 1 ? 1 : value
}

function smoothstep(edge0: number, edge1: number, value: number): number {
  const t = clamp01((value - edge0) / (edge1 - edge0))
  return t * t * (3 - 2 * t)
}

/** A repeatable pseudo-random number in [0, 1) for a grid cell. */
function hash(x: number, y: number): number {
  const value = Math.sin(x * 127.1 + y * 311.7) * 43758.5453
  return value - Math.floor(value)
}

/** Smooth noise in [0, 1], so neighbouring dots rust alike. */
function grain(x: number, y: number): number {
  const cellX = Math.floor(x)
  const cellY = Math.floor(y)
  const u = smoothstep(0, 1, x - cellX)
  const v = smoothstep(0, 1, y - cellY)
  const top = hash(cellX, cellY) * (1 - u) + hash(cellX + 1, cellY) * u
  const bottom =
    hash(cellX, cellY + 1) * (1 - u) + hash(cellX + 1, cellY + 1) * u
  return top * (1 - v) + bottom * v
}

/** A dot's heat `age` seconds after a front crosses it: a flare up to 1, then cooling. */
function flare(age: number): number {
  return (age / FRONT_GLOW) * Math.exp(1 - age / FRONT_GLOW)
}

function mix(from: Rgb, to: Rgb, amount: number): Rgb {
  return [
    from[0] + (to[0] - from[0]) * amount,
    from[1] + (to[1] - from[1]) * amount,
    from[2] + (to[2] - from[2]) * amount,
  ]
}

/** Any CSS color as RGB, read back from a painted pixel. */
function readColor(probe: CanvasRenderingContext2D, color: string): Rgb {
  probe.clearRect(0, 0, 1, 1)
  probe.fillStyle = '#000'
  probe.fillStyle = color
  probe.fillRect(0, 0, 1, 1)
  const [r, g, b] = probe.getImageData(0, 0, 1, 1).data
  return [r, g, b]
}

/** A soft round dot for each shade along `ramp`, from settled rust to full heat. */
function createSprites(ramp: Rgb[], scale: number) {
  const size = Math.ceil(8 * scale)
  return Array.from({ length: HEAT_STEPS }, (_, step) => {
    const sprite = document.createElement('canvas')
    sprite.width = size
    sprite.height = size
    const context = sprite.getContext('2d')
    if (!context) return sprite
    const position = (step / (HEAT_STEPS - 1)) * (ramp.length - 1)
    const from = Math.min(Math.floor(position), ramp.length - 2)
    const [r, g, b] = mix(ramp[from], ramp[from + 1], position - from)
    const half = size / 2
    const gradient = context.createRadialGradient(
      half,
      half,
      0,
      half,
      half,
      half,
    )
    gradient.addColorStop(0, `rgba(${r},${g},${b},1)`)
    gradient.addColorStop(0.55, `rgba(${r},${g},${b},1)`)
    gradient.addColorStop(1, `rgba(${r},${g},${b},0)`)
    context.fillStyle = gradient
    context.fillRect(0, 0, size, size)
    return sprite
  })
}

/** Resolves once the word has turned to rust (`rust-oxidize` in styles.css). */
function oxidized(word: HTMLElement | null): Promise<unknown> {
  const turning = (word?.getAnimations?.() ?? []).filter(
    (animation) => (animation as CSSAnimation).animationName === 'rust-oxidize',
  )
  return Promise.allSettled(turning.map((animation) => animation.finished))
}

/**
 * The hero's dot grid, rusting. Once the word "Rust" (`originRef`) has turned,
 * a front of heat leaves it: it slows as it spreads, and the dots it crosses
 * cool to rust, thinning out with distance. Dots near the pointer warm up and
 * rust too. It draws only while something moves, over the static dots it
 * matches, and holds still when reduced motion is asked for.
 */
export const RustDotField = forwardRef<
  RustDotFieldHandle,
  {
    originRef: RefObject<HTMLElement | null>
    /** Called once, as the first front leaves the word. */
    onIgnite?: () => void
  }
>(function RustDotField({ originRef, onIgnite }, ref) {
  const canvasRef = useRef<HTMLCanvasElement>(null)
  const pulseRef = useRef<RustDotFieldHandle['pulse']>(() => {})
  const onIgniteRef = useRef(onIgnite)
  onIgniteRef.current = onIgnite

  useImperativeHandle(ref, () => ({
    pulse: (clientX, clientY, strength) =>
      pulseRef.current(clientX, clientY, strength),
  }))

  useEffect(() => {
    const canvas = canvasRef.current
    const context = canvas?.getContext('2d')
    const probe = document
      .createElement('canvas')
      .getContext('2d', { willReadFrequently: true })
    if (!canvas || !context || !probe) {
      onIgniteRef.current?.()
      return
    }

    const reducedMotion = window.matchMedia('(prefers-reduced-motion: reduce)')
    let width = 0
    let height = 0
    let scale = 1
    let columns = 0
    let rows = 0
    /** Per dot: how rusted it ends up, how rusted it is, its pointer heat, noise. */
    let settled = new Float32Array(0)
    let rust = new Float32Array(0)
    let warmth = new Float32Array(0)
    let noise = new Float32Array(0)
    let sprites: HTMLCanvasElement[] = []
    let dark = true
    let fronts: Front[] = []
    let origin: { x: number; y: number } | null = null
    let pointer: { x: number; y: number } | null = null
    /** Whether the first front has left the word. */
    let ignited = false
    let frame = 0
    let lastFrameAt = 0
    let disposed = false

    const readPalette = () => {
      const styles = getComputedStyle(canvas)
      const rustColor = readColor(probe, styles.getPropertyValue('--brand-cta'))
      const [r, g, b] = readColor(
        probe,
        styles.getPropertyValue('--background'),
      )
      dark = r * 0.2126 + g * 0.7152 + b * 0.0722 < 128
      // Heat runs through amber to white-hot on a dark page and to a deep red on a light one.
      sprites = createSprites(
        dark
          ? [rustColor, mix(rustColor, [255, 150, 70], 0.8), [255, 216, 164]]
          : [rustColor, mix(rustColor, [150, 30, 0], 0.5), [112, 20, 0]],
        scale,
      )
    }

    const locateOrigin = () => {
      const target = originRef.current
      if (!target) return null
      const bounds = canvas.getBoundingClientRect()
      const rect = target.getBoundingClientRect()
      return {
        x: rect.left + rect.width / 2 - bounds.left,
        y: rect.top + rect.height / 2 - bounds.top,
      }
    }

    /** How rusted each dot ends up once the first front has passed. */
    const settle = () => {
      if (!origin) return
      const outer = Math.min(RUST_OUTER_RADIUS, Math.max(width * 0.6, 360))
      for (let row = 0; row < rows; row++) {
        for (let column = 0; column < columns; column++) {
          const index = row * columns + column
          const x = PITCH / 2 + column * PITCH
          const y = PITCH / 2 + row * PITCH
          const distance = Math.hypot(x - origin.x, y - origin.y)
          const patch = noise[index]
          const reach =
            1 -
            smoothstep(RUST_INNER_RADIUS, outer, distance + (patch - 0.5) * 320)
          const speckle = hash(column + 17, row + 43)
          settled[index] =
            reach * smoothstep(0.2, 0.8, patch * 0.7 + speckle * 0.5)
        }
      }
    }

    const resize = () => {
      const bounds = canvas.getBoundingClientRect()
      width = Math.round(bounds.width)
      height = Math.round(bounds.height)
      scale = Math.min(window.devicePixelRatio || 1, 2)
      canvas.width = Math.round(width * scale)
      canvas.height = Math.round(height * scale)
      columns = Math.ceil(width / PITCH)
      rows = Math.ceil((height * VISIBLE_HEIGHT) / PITCH)
      const count = columns * rows
      settled = new Float32Array(count)
      rust = new Float32Array(count)
      warmth = new Float32Array(count)
      noise = new Float32Array(count)
      for (let row = 0; row < rows; row++) {
        for (let column = 0; column < columns; column++) {
          noise[row * columns + column] =
            grain(column / 9, row / 9) * 0.65 +
            grain(column / 3.5 + 40, row / 3.5 + 40) * 0.35
        }
      }
      origin = locateOrigin()
      settle()
      // A front still on its way rusts the new grid itself.
      if (ignited && !fronts.some((front) => front.oxidizes)) rust.set(settled)
      readPalette()
      schedule()
    }

    const draw = (now: number) => {
      frame = 0
      if (disposed) return
      const elapsed = Math.min(Math.max((now - lastFrameAt) / 1000, 0), 0.05)
      lastFrameAt = now
      context.setTransform(scale, 0, 0, scale, 0, 0)
      context.clearRect(0, 0, width, height)

      fronts = fronts.filter(
        (front) => (now - front.startedAt) / 1000 < FRONT_LIFETIME,
      )

      let moving = fronts.length > 0
      const cooling = Math.exp(-elapsed / 0.5)
      for (let row = 0; row < rows; row++) {
        const y = PITCH / 2 + row * PITCH
        for (let column = 0; column < columns; column++) {
          const index = row * columns + column
          const x = PITCH / 2 + column * PITCH

          let heat = 0
          for (const front of fronts) {
            const distance =
              Math.hypot(x - front.x, y - front.y) +
              (noise[index] - 0.5) * FRONT_RAGGEDNESS
            // How far along its reach the front finds this dot; it never gets past 1.
            const along = Math.max(distance / front.reach, 0)
            if (along >= 1) continue
            const age =
              (now - front.startedAt) / 1000 +
              FRONT_SLOWING * Math.log(1 - along)
            if (age <= 0) continue
            const glow = front.strength * (1 - along * along) * flare(age)
            if (glow > heat) heat = glow
            if (front.oxidizes) {
              const reached = settled[index] * smoothstep(0, 0.5, age)
              if (reached > rust[index]) rust[index] = reached
            }
          }

          const before = warmth[index]
          let warm = before * cooling
          // A dot a resting pointer keeps at a steady heat has nothing new to draw.
          let held = false
          if (pointer) {
            const distance = Math.hypot(x - pointer.x, y - pointer.y)
            if (distance < POINTER_RADIUS) {
              const near = 1 - distance / POINTER_RADIUS
              const target = near * near * 0.8
              if (target > warm) {
                warm += (target - warm) * 0.35
                held = Math.abs(warm - before) < 0.005
              }
              // What the pointer warms stays a little rusted.
              const touched = near * 0.45
              if (touched > rust[index]) rust[index] = touched
            }
          }
          if (warm < 0.004) warm = 0
          warmth[index] = warm
          if (warm > 0 && !held) moving = true
          if (warm > heat) heat = warm

          const oxide = rust[index]
          if (oxide < 0.03 && heat < 0.02) continue
          const radius = 1.5 + heat * 0.7
          context.globalAlpha = clamp01(oxide * (dark ? 0.62 : 0.78) + heat)
          context.drawImage(
            sprites[
              Math.min(HEAT_STEPS - 1, Math.round(heat * (HEAT_STEPS - 1)))
            ],
            x - radius,
            y - radius,
            radius * 2,
            radius * 2,
          )
        }
      }
      context.globalAlpha = 1
      if (moving) schedule()
      else lastFrameAt = 0
    }

    const schedule = () => {
      if (frame || disposed) return
      if (!lastFrameAt) lastFrameAt = performance.now()
      frame = requestAnimationFrame(draw)
    }

    const startFront = (front: Omit<Front, 'startedAt'>) => {
      if (reducedMotion.matches) return
      fronts.push({ ...front, startedAt: performance.now() })
      lastFrameAt = performance.now()
      schedule()
    }

    pulseRef.current = (clientX, clientY, strength = 0.5) => {
      const bounds = canvas.getBoundingClientRect()
      startFront({
        x: clientX - bounds.left,
        y: clientY - bounds.top,
        strength,
        reach: PULSE_REACH,
        oxidizes: false,
      })
    }

    const onPointerMove = (event: PointerEvent) => {
      if (event.pointerType !== 'mouse' || reducedMotion.matches) return
      const bounds = canvas.getBoundingClientRect()
      const x = event.clientX - bounds.left
      const y = event.clientY - bounds.top
      const inside = x >= 0 && x <= width && y >= 0 && y <= height
      if (!inside && !pointer) return
      pointer = inside ? { x, y } : null
      schedule()
    }

    /** The pointer left the window: what it warmed cools. */
    const onPointerLeave = () => {
      if (!pointer) return
      pointer = null
      schedule()
    }

    const onMotionChange = () => {
      if (reducedMotion.matches) {
        fronts = []
        pointer = null
        if (ignited) rust.set(settled)
      }
      schedule()
    }

    resize()
    const resizeObserver = new ResizeObserver(resize)
    resizeObserver.observe(canvas)
    const themeObserver = new MutationObserver(() => {
      readPalette()
      schedule()
    })
    themeObserver.observe(document.documentElement, {
      attributes: true,
      attributeFilter: ['class'],
    })
    window.addEventListener('pointermove', onPointerMove, { passive: true })
    document.documentElement.addEventListener('pointerleave', onPointerLeave)
    reducedMotion.addEventListener('change', onMotionChange)

    // The first front leaves once the headline is in its final typeface and
    // the word has turned.
    let cancelled = false
    void Promise.all([document.fonts?.ready, oxidized(originRef.current)]).then(
      () => {
        if (cancelled) return
        ignited = true
        origin = locateOrigin()
        settle()
        if (reducedMotion.matches) {
          rust.set(settled)
          schedule()
        } else if (origin) {
          startFront({
            ...origin,
            strength: 1,
            reach: FRONT_REACH,
            oxidizes: true,
          })
        }
        onIgniteRef.current?.()
      },
    )

    return () => {
      cancelled = true
      disposed = true
      cancelAnimationFrame(frame)
      resizeObserver.disconnect()
      themeObserver.disconnect()
      window.removeEventListener('pointermove', onPointerMove)
      document.documentElement.removeEventListener(
        'pointerleave',
        onPointerLeave,
      )
      reducedMotion.removeEventListener('change', onMotionChange)
    }
  }, [originRef])

  return (
    <div
      className="pointer-events-none absolute inset-0 z-0 [mask-image:radial-gradient(ellipse_80%_70%_at_50%_0%,black_40%,transparent_100%)]"
      aria-hidden
    >
      <div className="absolute inset-0 bg-[radial-gradient(circle,var(--border)_1px,transparent_1px)] bg-[length:18px_18px]" />
      <canvas ref={canvasRef} className="absolute inset-0 h-full w-full" />
    </div>
  )
})

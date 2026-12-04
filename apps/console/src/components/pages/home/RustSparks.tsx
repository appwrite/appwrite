'use client'

import {
  forwardRef,
  useEffect,
  useImperativeHandle,
  useRef,
  type RefObject,
} from 'react'

/** Sparks fall slower than in life, in CSS pixels per second squared, so an arc can be followed. */
const GRAVITY = 540
/** The share of its speed a spark loses to the air each second. */
const DRAG = 1.1
/** A spark is drawn as the streak it covers in this many seconds. */
const EXPOSURE = 0.034
/** Seconds the trail of a spark takes to fade once the spark has gone out. */
const TRAIL_FADE = 3
/** The width of a trail, in CSS pixels. */
const TRAIL_WIDTH = 0.8
/** Sparks the torch throws each second as it crosses the word, on a wide hero. */
const TORCH_RATE = 110
/** Sparks in the strike that ends the pass, on a wide hero. */
const STRIKE_COUNT = 110
/** Seconds over which the strike's sparks leave the word. */
const STRIKE_BLOOM = 0.16
/** Shades between a spark's last glow and white heat. */
const HEAT_STEPS = 20
/** `--rust-forged` once the torch has crossed the whole word (`rust-forge` in styles.css). */
const FORGED = 149
/** The white-hot point of the pass trails its front by this share of the word. */
const TORCH_LAG = 0.09
/** The torch throws its sparks up and back the way it came: this far off straight up, in radians. */
const TORCH_LEAN = 0.6
/** A canvas holds at most this many pixels, whatever the screen. */
const MAX_PIXELS = 6_000_000

export type RustSparksHandle = {
  /** Throws sparks from a point in the viewport, on past it in the reading direction. */
  spray: (clientX: number, clientY: number, strength?: number) => void
}

type Rgb = [number, number, number]

type Spark = {
  x: number
  y: number
  vx: number
  vy: number
  /** Seconds since it was thrown; below 0 while it waits its turn in a burst. */
  age: number
  life: number
  width: number
  /** How much of gravity it feels: an ember floats. */
  weight: number
  drag: number
  /** Seconds into its life at which it bursts into smaller sparks; 0 when it does not. */
  forksAt: number
  /** Where its flicker starts. */
  phase: number
  /** The path it has flown, as x, y pairs; an ember leaves none. */
  path: number[] | null
}

type Trail = { path: number[]; age: number }

/** The top edge of a panel in the hero: a spark that lands on it bounces. */
type Surface = { left: number; right: number; top: number }

/** A spark's color from its last glow to white heat, on a dark page and on a light one. */
const DARK_HEAT: Rgb[] = [
  [122, 42, 18],
  [176, 66, 26],
  [226, 104, 48],
  [255, 150, 78],
  [255, 196, 128],
  [255, 232, 190],
  [255, 248, 236],
]
const LIGHT_HEAT: Rgb[] = [
  [95, 35, 14],
  [130, 48, 18],
  [165, 62, 22],
  [196, 78, 28],
  [222, 98, 34],
  [240, 120, 40],
]

function random(min: number, max: number): number {
  return min + Math.random() * (max - min)
}

/** A number around 0, most often near it. */
function scatter(): number {
  return Math.random() + Math.random() + Math.random() - 1.5
}

function ramp(stops: Rgb[]): string[] {
  return Array.from({ length: HEAT_STEPS }, (_, step) => {
    const position = (step / (HEAT_STEPS - 1)) * (stops.length - 1)
    const from = Math.min(Math.floor(position), stops.length - 2)
    const amount = position - from
    const [r, g, b] = stops[from].map((channel, index) =>
      Math.round(channel + (stops[from + 1][index] - channel) * amount),
    )
    return `rgb(${r} ${g} ${b})`
  })
}

/** Whether a CSS color is a dark one, read back from a painted pixel. */
function isDark(probe: CanvasRenderingContext2D, color: string): boolean {
  probe.clearRect(0, 0, 1, 1)
  probe.fillStyle = '#000'
  probe.fillStyle = color
  probe.fillRect(0, 0, 1, 1)
  const [r, g, b] = probe.getImageData(0, 0, 1, 1).data
  return r * 0.2126 + g * 0.7152 + b * 0.0722 < 128
}

/** The pass of the torch over the word (`rust-forge` in styles.css), while it is still to come or under way. */
function findForge(word: HTMLElement | null): Animation | null {
  return (
    word
      ?.getAnimations?.()
      .find(
        (animation) =>
          (animation as CSSAnimation).animationName === 'rust-forge',
      ) ?? null
  )
}

/**
 * The launch moment of the Rust hero. A torch crosses the word "Rust"
 * (`originRef`) and throws sparks from its white-hot point; as it leaves the
 * word a last strike bursts from it, the hero lights up, and `onIgnite` is
 * called. Sparks fork as steel sparks do, bounce off the panels they land on
 * (`data-spark-surface`) and leave the trail a long exposure would keep.
 * `spray` throws a few more, for each run the benchmark finishes.
 *
 * Trails are drawn behind the page and sparks in front of it, except over
 * the word itself, which they pass behind so that it reads through its own
 * burst. Nothing is drawn between two events, and nothing at all when
 * reduced motion is asked for.
 */
export const RustSparks = forwardRef<
  RustSparksHandle,
  {
    originRef: RefObject<HTMLElement | null>
    /** Called once, as the strike lands. */
    onIgnite?: () => void
  }
>(function RustSparks({ originRef, onIgnite }, ref) {
  const trailsRef = useRef<HTMLCanvasElement>(null)
  const sparksRef = useRef<HTMLCanvasElement>(null)
  const flashRef = useRef<HTMLDivElement>(null)
  const sprayRef = useRef<RustSparksHandle['spray']>(() => {})
  const onIgniteRef = useRef(onIgnite)
  onIgniteRef.current = onIgnite

  useImperativeHandle(ref, () => ({
    spray: (clientX, clientY, strength) =>
      sprayRef.current(clientX, clientY, strength),
  }))

  useEffect(() => {
    const trailCanvas = trailsRef.current
    const sparkCanvas = sparksRef.current
    const trailContext = trailCanvas?.getContext('2d')
    const sparkContext = sparkCanvas?.getContext('2d')
    const probe = document
      .createElement('canvas')
      .getContext('2d', { willReadFrequently: true })
    if (
      !trailCanvas ||
      !sparkCanvas ||
      !trailContext ||
      !sparkContext ||
      !probe
    ) {
      onIgniteRef.current?.()
      return
    }

    const reducedMotion = window.matchMedia('(prefers-reduced-motion: reduce)')
    let width = 0
    let height = 0
    let scale = 1
    /** Fewer sparks on a narrow hero. */
    let density = 1
    let dark = true
    let heat: string[] = []
    let sparks: Spark[] = []
    let trails: Trail[] = []
    let surfaces: Surface[] = []
    /** The pass of the torch, while it is under way. */
    let forge: Animation | null = null
    let struck = false
    /** Sparks the torch owes from the last frame. */
    let owed = 0
    let frame = 0
    let lastFrameAt = 0
    let disposed = false

    const readTheme = () => {
      dark = isDark(
        probe,
        getComputedStyle(sparkCanvas).getPropertyValue('--background'),
      )
      heat = ramp(dark ? DARK_HEAT : LIGHT_HEAT)
    }

    const measureSurfaces = () => {
      const bounds = sparkCanvas.getBoundingClientRect()
      surfaces = Array.from(
        sparkCanvas.parentElement?.querySelectorAll<HTMLElement>(
          '[data-spark-surface]',
        ) ?? [],
        (panel) => {
          const rect = panel.getBoundingClientRect()
          return {
            left: rect.left - bounds.left,
            right: rect.right - bounds.left,
            top: rect.top - bounds.top,
          }
        },
      )
    }

    /** The word, in the canvases' own coordinates. */
    const locateWord = () => {
      const word = originRef.current
      if (!word) return null
      const bounds = sparkCanvas.getBoundingClientRect()
      const rect = word.getBoundingClientRect()
      return {
        left: rect.left - bounds.left,
        top: rect.top - bounds.top,
        width: rect.width,
        height: rect.height,
      }
    }

    const resize = () => {
      const bounds = sparkCanvas.getBoundingClientRect()
      width = Math.round(bounds.width)
      height = Math.round(bounds.height)
      scale = Math.min(
        window.devicePixelRatio || 1,
        2,
        Math.sqrt(MAX_PIXELS / Math.max(width * height, 1)),
      )
      for (const canvas of [trailCanvas, sparkCanvas]) {
        canvas.width = Math.round(width * scale)
        canvas.height = Math.round(height * scale)
      }
      density = Math.min(Math.max(width / 1280, 0.45), 1)
      measureSurfaces()
      schedule()
    }

    const throwSpark = (
      x: number,
      y: number,
      angle: number,
      speed: number,
      life: number,
      {
        width: sparkWidth = 1.2,
        forks = false,
        weight = 1,
        drag = DRAG,
        trail = true,
        delay = 0,
      } = {},
    ) => {
      sparks.push({
        x,
        y,
        vx: Math.cos(angle) * speed,
        vy: Math.sin(angle) * speed,
        age: -delay,
        life,
        width: sparkWidth,
        weight,
        drag,
        forksAt: forks ? life * random(0.34, 0.7) : 0,
        phase: random(0, Math.PI * 2),
        path: trail ? [x, y] : null,
      })
    }

    /** An ember: a spark that has lost its speed and floats down as it dies. */
    const throwEmber = (x: number, y: number) => {
      throwSpark(
        x,
        y,
        -Math.PI / 2 + scatter() * 1.5,
        random(50, 210),
        random(1.8, 3.4),
        {
          width: random(0.9, 1.4),
          weight: 0.22,
          drag: 1.7,
          trail: false,
        },
      )
    }

    /** A steel spark bursts into a few smaller ones before it goes out. */
    const fork = (spark: Spark) => {
      const heading = Math.atan2(spark.vy, spark.vx)
      const speed = Math.hypot(spark.vx, spark.vy)
      const count = 2 + Math.floor(Math.random() * 3)
      for (let index = 0; index < count; index++) {
        throwSpark(
          spark.x,
          spark.y,
          heading + random(-1.15, 1.15),
          speed * random(0.35, 0.8) + random(40, 120),
          random(0.22, 0.5),
          { width: spark.width * 0.7 },
        )
      }
    }

    /** The light of the strike, behind the page. */
    const flash = (x: number, y: number) => {
      const light = flashRef.current
      if (!light?.animate) return
      light.style.setProperty('--flash-x', `${x}px`)
      light.style.setProperty('--flash-y', `${y}px`)
      light.animate(
        [
          { opacity: 0, transform: 'scale(0.5)' },
          { opacity: 1, transform: 'scale(0.86)', offset: 0.09 },
          { opacity: 0, transform: 'scale(1.2)' },
        ],
        { duration: 2400, easing: 'cubic-bezier(0.2, 0.7, 0.2, 1)' },
      )
    }

    /** The pass is over: the last sparks leave the word and the hero lights up. */
    const strike = () => {
      if (struck) return
      struck = true
      forge = null
      const word = locateWord()
      if (word && !reducedMotion.matches) {
        measureSurfaces()
        for (let index = 0; index < STRIKE_COUNT * density; index++) {
          throwSpark(
            word.left + word.width * random(0.12, 1),
            word.top + word.height * random(0.36, 0.7),
            -Math.PI / 2 + scatter() * 2,
            160 + 620 * Math.random() ** 1.7,
            random(0.7, 1.6),
            {
              width: random(0.9, 1.7),
              forks: Math.random() < 0.5,
              // Most leave at once and a few a moment later: a burst blooms.
              delay: STRIKE_BLOOM * Math.random() ** 2,
            },
          )
        }
        for (let index = 0; index < 28 * density; index++) {
          throwEmber(
            word.left + word.width * Math.random(),
            word.top + word.height * random(0.3, 0.7),
          )
        }
        flash(word.left + word.width / 2, word.top + word.height / 2)
        schedule()
      }
      onIgniteRef.current?.()
    }

    /** Throws the sparks of one frame from the torch's white-hot point. */
    const followTorch = (elapsed: number) => {
      const element = originRef.current
      const word = locateWord()
      if (!element || !word || forge?.playState !== 'running') {
        strike()
        return
      }
      const forged = parseFloat(
        getComputedStyle(element).getPropertyValue('--rust-forged'),
      )
      // Past the word, or in a browser that cannot say how far the torch is.
      if (!(forged < FORGED)) {
        strike()
        return
      }
      const along = forged / 100 - TORCH_LAG
      if (along < 0 || along > 1) return
      owed += TORCH_RATE * density * elapsed
      for (; owed >= 1; owed--) {
        const fast = Math.random() < 0.2
        throwSpark(
          word.left + word.width * along + random(-3, 3),
          word.top + word.height * random(0.3, 0.62),
          // The torch crosses the word from left to right in every language,
          // so back is to the left. The fan clears the word as it is forged.
          -Math.PI / 2 - TORCH_LEAN + scatter() * 0.8,
          fast ? random(560, 860) : 240 + 360 * Math.random() ** 1.5,
          fast ? random(0.35, 0.6) : random(0.5, 1.1),
          {
            width: fast ? random(0.8, 1.1) : random(0.9, 1.5),
            forks: !fast && Math.random() < 0.4,
          },
        )
      }
    }

    const drawTrail = (path: number[], alpha: number) => {
      if (path.length < 4 || alpha < 0.004) return
      trailContext.globalAlpha = alpha
      trailContext.beginPath()
      trailContext.moveTo(path[0], path[1])
      for (let index = 2; index < path.length; index += 2) {
        trailContext.lineTo(path[index], path[index + 1])
      }
      trailContext.stroke()
    }

    const draw = (now: number) => {
      frame = 0
      if (disposed) return
      // A frame can be stamped a moment before the one that scheduled it.
      const elapsed = Math.min(Math.max((now - lastFrameAt) / 1000, 0), 0.05)
      lastFrameAt = now
      if (forge) followTorch(elapsed)

      for (const context of [trailContext, sparkContext]) {
        context.setTransform(scale, 0, 0, scale, 0, 0)
        context.clearRect(0, 0, width, height)
        // Light adds up on a dark page; on a light one a spark is a mark of rust.
        context.globalCompositeOperation = dark ? 'lighter' : 'source-over'
        context.lineCap = 'round'
        context.lineJoin = 'round'
      }
      const trailColor = heat[Math.round(HEAT_STEPS * 0.55)]
      trailContext.lineWidth = TRAIL_WIDTH
      trailContext.strokeStyle = trailColor
      const trailAlpha = dark ? 0.24 : 0.2
      // A spark over the word is drawn behind the page with the trails, so the
      // word reads through its own burst.
      const word = sparks.length > 0 ? locateWord() : null
      const overWord = (x: number, y: number) =>
        word !== null &&
        x >= word.left - 4 &&
        x <= word.left + word.width + 4 &&
        y >= word.top &&
        y <= word.top + word.height

      for (let index = trails.length - 1; index >= 0; index--) {
        const trail = trails[index]
        trail.age += elapsed
        if (trail.age >= TRAIL_FADE) {
          trails[index] = trails[trails.length - 1]
          trails.pop()
          continue
        }
        drawTrail(trail.path, trailAlpha * (1 - trail.age / TRAIL_FADE) ** 2)
      }

      for (let index = sparks.length - 1; index >= 0; index--) {
        const spark = sparks[index]
        spark.age += elapsed
        if (spark.age < 0) continue
        const gone =
          spark.age >= spark.life ||
          spark.y > height + 40 ||
          spark.x < -60 ||
          spark.x > width + 60
        if (gone) {
          if (spark.path) trails.push({ path: spark.path, age: 0 })
          sparks[index] = sparks[sparks.length - 1]
          sparks.pop()
          continue
        }

        const fromY = spark.y
        const slowing = Math.exp(-spark.drag * elapsed)
        spark.vy += GRAVITY * spark.weight * elapsed
        spark.vx *= slowing
        spark.vy *= slowing
        spark.x += spark.vx * elapsed
        spark.y += spark.vy * elapsed

        if (spark.vy > 0) {
          for (const surface of surfaces) {
            if (
              fromY <= surface.top &&
              spark.y > surface.top &&
              spark.x >= surface.left &&
              spark.x <= surface.right
            ) {
              // It lands, loses most of its speed and skips on.
              spark.y = surface.top - (spark.y - surface.top) * 0.3
              spark.vy *= -0.3
              spark.vx *= 0.72
              spark.life = Math.min(spark.life, spark.age + random(0.2, 0.5))
              spark.forksAt = 0
              break
            }
          }
        }

        if (spark.forksAt && spark.age >= spark.forksAt) {
          spark.forksAt = 0
          fork(spark)
        }

        if (spark.path) {
          const last = spark.path.length - 2
          if (
            Math.abs(spark.x - spark.path[last]) +
              Math.abs(spark.y - spark.path[last + 1]) >
            3
          ) {
            spark.path.push(spark.x, spark.y)
          }
          drawTrail(spark.path, trailAlpha)
        }

        // 1 as it leaves, 0 as it goes out.
        const warmth = 1 - spark.age / spark.life
        const speed = Math.hypot(spark.vx, spark.vy) || 1
        // The streak of one exposure, which cannot reach back past where it left.
        const streak = Math.min(
          Math.max(speed * Math.min(EXPOSURE, spark.age), 1.2),
          30,
        )
        const flicker = 0.8 + 0.2 * Math.sin(spark.phase + spark.age * 46)
        const alpha = Math.min(1, warmth * 2.4) * flicker
        const tailX = spark.x - (spark.vx / speed) * streak
        const tailY = spark.y - (spark.vy / speed) * streak
        const behind = overWord(spark.x, spark.y) || overWord(tailX, tailY)
        const context = behind ? trailContext : sparkContext
        context.strokeStyle =
          heat[Math.min(HEAT_STEPS - 1, Math.floor(warmth ** 0.8 * HEAT_STEPS))]
        context.beginPath()
        context.moveTo(tailX, tailY)
        context.lineTo(spark.x, spark.y)
        // Its glow, then the spark itself.
        context.globalAlpha = alpha * 0.16
        context.lineWidth = spark.width * 4.5
        context.stroke()
        context.globalAlpha = alpha
        context.lineWidth = spark.width
        context.stroke()
        if (behind) {
          trailContext.lineWidth = TRAIL_WIDTH
          trailContext.strokeStyle = trailColor
        }
      }

      trailContext.globalAlpha = 1
      sparkContext.globalAlpha = 1
      if (forge || sparks.length > 0 || trails.length > 0) schedule()
      else lastFrameAt = 0
    }

    const schedule = () => {
      if (frame || disposed) return
      if (!lastFrameAt) lastFrameAt = performance.now()
      frame = requestAnimationFrame(draw)
    }

    sprayRef.current = (clientX, clientY, strength = 0.5) => {
      if (reducedMotion.matches) return
      const bounds = sparkCanvas.getBoundingClientRect()
      const x = clientX - bounds.left
      const y = clientY - bounds.top
      if (x < 0 || x > width || y < 0 || y > height) return
      measureSurfaces()
      const forward = getComputedStyle(sparkCanvas).direction === 'rtl' ? -1 : 1
      for (let index = 0; index < (12 + 44 * strength) * density; index++) {
        throwSpark(
          x,
          y,
          -Math.PI / 2 + forward * random(0.08, 1.2),
          110 + 400 * Math.random() ** 1.5,
          random(0.5, 1.1),
          { width: random(0.8, 1.4), forks: Math.random() < 0.35 },
        )
      }
      schedule()
    }

    const onMotionChange = () => {
      if (!reducedMotion.matches) return
      sparks = []
      trails = []
      schedule()
    }

    readTheme()
    resize()
    const resizeObserver = new ResizeObserver(resize)
    resizeObserver.observe(sparkCanvas)
    const themeObserver = new MutationObserver(readTheme)
    themeObserver.observe(document.documentElement, {
      attributes: true,
      attributeFilter: ['class'],
    })
    reducedMotion.addEventListener('change', onMotionChange)

    // The pass starts once the headline is in its final typeface. Its CSS
    // animation waits out a delay sized for a page that is slow to hydrate:
    // skip what is left of it.
    let cancelled = false
    void Promise.resolve(document.fonts?.ready).then(() => {
      if (cancelled) return
      forge = reducedMotion.matches ? null : findForge(originRef.current)
      if (!forge) {
        strike()
        return
      }
      const delay = Number(forge.effect?.getComputedTiming().delay ?? 0)
      if (Number(forge.currentTime ?? 0) < delay) forge.currentTime = delay
      schedule()
    })

    return () => {
      cancelled = true
      disposed = true
      cancelAnimationFrame(frame)
      resizeObserver.disconnect()
      themeObserver.disconnect()
      reducedMotion.removeEventListener('change', onMotionChange)
    }
  }, [originRef])

  return (
    <>
      <div
        className="pointer-events-none absolute inset-x-0 top-0 z-0 h-[min(100%,62rem)] overflow-hidden"
        aria-hidden
      >
        <div ref={flashRef} className="rust-hero-flash" />
        <canvas ref={trailsRef} className="absolute inset-0 h-full w-full" />
      </div>
      <canvas
        ref={sparksRef}
        className="pointer-events-none absolute inset-x-0 top-0 z-[2] h-[min(100%,62rem)] w-full"
        aria-hidden
      />
    </>
  )
})

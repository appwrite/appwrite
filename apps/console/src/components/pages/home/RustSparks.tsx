'use client'

import {
  forwardRef,
  useEffect,
  useImperativeHandle,
  useRef,
  type RefObject,
} from 'react'
import {
  createWeldOverlay,
  WELD_COOLS,
  type WeldOverlay,
} from '@/components/pages/home/rust-weld-overlay'
import { arcAt } from '@/lib/marketing/rust-weld'

/** Sparks fall slower than in life, in CSS pixels per second squared, so a shower can be followed. */
const GRAVITY = 1100
/** The share of its speed a spark loses to the air each second. */
const DRAG = 0.9
/** A spark is drawn as the streak it covers in this many seconds. */
const EXPOSURE = 0.026
/** Seconds the trail of a spark takes to fade once the spark has gone out. */
const TRAIL_FADE = 1.1
/** The width of a trail, in CSS pixels. */
const TRAIL_WIDTH = 0.8
/** Drops of spatter the arc throws each second as it crosses the word, on a wide hero. */
const SPATTER_RATE = 95
/** Drops in the crackle the arc breaks with, on a wide hero. */
const BREAK_COUNT = 110
/** Seconds over which the drops of the break leave the weld. */
const BREAK_BLOOM = 0.16
/** Shades between a spark's last glow and white heat. */
const HEAT_STEPS = 20
/** How far behind the arc, in widths of the word, the bead has cooled to rust (`rust-weld` in styles.css). */
const BEAD_COOLS = 0.92
/** Points along the word from which the bead glows. */
const BEAD_POINTS = 12
/** Where the arc runs over the letters themselves: every how many points of its path the bead glows from, and for how many seconds after the arc has passed. */
const BEAD_STRIDE = 12
const BEAD_GLOWS = 1.1
/** An arc catches on the second touch: seconds after the first at which it goes out, then lights for good. */
const TOUCHES = [0.05, 0.13]
/** Seconds the arc holds one brightness before it changes. */
const FLICKER = 0.03
/** Seconds between two puffs of the smoke the arc gives off. */
const SMOKE_EVERY = 0.08
/** How much the arc's smoke shows at most, on a dark page and on a light one. */
const SMOKE_DARK = 0.05
const SMOKE_LIGHT = 0.045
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
  /** Times it can still bounce off a panel before it comes to rest there. */
  bounces: number
  /** Where its flicker starts. */
  phase: number
  /** The path it has flown, as x, y pairs; an ember leaves none. */
  path: number[] | null
}

type Trail = { path: number[]; age: number }

/** A puff of the smoke that rises off the weld. */
type Puff = {
  x: number
  y: number
  vx: number
  vy: number
  age: number
  life: number
  /** Its radius as it leaves the arc; it spreads as it rises. */
  size: number
  /** Where its sway starts. */
  turn: number
}

/** The top edge of a panel in the hero: a spark that lands on it bounces. */
type Surface = { left: number; right: number; top: number }

/** The light of a weld, as RGB channels: the arc's core, the bloom and the halo around it, the light it casts on the hero, the smoke it lights, and the glow of the hot bead. */
type ArcTone = {
  core: string
  bloom: string
  halo: string
  cast: string
  smoke: string
  bead: string
}

const DARK_ARC: ArcTone = {
  core: '255, 255, 255',
  bloom: '204, 226, 255',
  halo: '112, 160, 255',
  cast: '140, 184, 255',
  smoke: '188, 208, 255',
  bead: '255, 132, 50',
}
/** On a light page the arc cannot outshine the paper: it shows by its blue. */
const LIGHT_ARC: ArcTone = {
  core: '255, 255, 255',
  bloom: '128, 180, 255',
  halo: '64, 128, 255',
  cast: '92, 148, 255',
  smoke: '104, 116, 140',
  bead: '236, 104, 28',
}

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

/** A soft round puff of smoke in one tone, to be drawn at any size. */
function paintSmoke(tone: string): HTMLCanvasElement | null {
  const sprite = document.createElement('canvas')
  sprite.width = 96
  sprite.height = 96
  const context = sprite.getContext('2d')
  if (!context) return null
  const gradient = context.createRadialGradient(48, 48, 0, 48, 48, 48)
  gradient.addColorStop(0, `rgba(${tone}, 1)`)
  gradient.addColorStop(0.4, `rgba(${tone}, 0.42)`)
  gradient.addColorStop(1, `rgba(${tone}, 0)`)
  context.fillStyle = gradient
  context.fillRect(0, 0, 96, 96)
  return sprite
}

/** A soft round glow in one tone, to be drawn at any size. */
function paintGlow(tone: string): HTMLCanvasElement | null {
  const sprite = document.createElement('canvas')
  sprite.width = 64
  sprite.height = 64
  const context = sprite.getContext('2d')
  if (!context) return null
  const gradient = context.createRadialGradient(32, 32, 0, 32, 32, 32)
  gradient.addColorStop(0, `rgba(${tone}, 1)`)
  gradient.addColorStop(0.45, `rgba(${tone}, 0.35)`)
  gradient.addColorStop(1, `rgba(${tone}, 0)`)
  context.fillStyle = gradient
  context.fillRect(0, 0, 64, 64)
  return sprite
}

/** Whether the arc is lit, this long after it first touched the word. */
function isLit(age: number): boolean {
  return age < TOUCHES[0] || age >= TOUCHES[1]
}

/** The weld of the word (`rust-weld` in styles.css), while it is still to come or under way. */
function findWeld(word: HTMLElement | null): Animation | null {
  return (
    word
      ?.getAnimations?.()
      .find(
        (animation) =>
          (animation as CSSAnimation).animationName === 'rust-weld',
      ) ?? null
  )
}

/**
 * The launch moment of the Rust hero: the word "Rust" (`originRef`) is
 * welded. An arc catches at its first letter and runs along the strokes of
 * each letter in turn, lifting between them: a point of blue-white light
 * that is never steady, the light it casts on the hero, the smoke that rises
 * off it, and the spatter it throws, which falls, bounces off the panels it
 * lands on (`data-spark-surface`) and leaves the trail a long exposure would
 * keep. Where it has passed, the letters turn white, then cool through
 * yellow, orange and red to rusted metal (rust-weld-overlay.ts paints them
 * in a canvas over the word while it lasts), and the bead glows behind them.
 * As the arc breaks, a last crackle leaves the weld, the hero lights up, and
 * `onIgnite` is called. `spray` throws a few more sparks, for each run the
 * benchmark finishes.
 *
 * Where the letters cannot be painted, or the script arrives once the weld
 * is under way, CSS sweeps the weld across the word instead (`rust-weld` in
 * styles.css) and the arc follows it.
 *
 * Only the arc itself flickers hard, and it is small; the light it casts is
 * wide, dim and steadier, so nothing on the page flashes over an area that
 * could trouble a viewer.
 *
 * Light, smoke and trails are drawn behind the page; the arc and the sparks
 * in front of it, except sparks over the word itself, which pass behind it so
 * that it reads through its own shower. Nothing is drawn between two events,
 * and nothing at all when reduced motion is asked for.
 */
export const RustSparks = forwardRef<
  RustSparksHandle,
  {
    originRef: RefObject<HTMLElement | null>
    /** Called once, as the arc breaks. */
    onIgnite?: () => void
  }
>(function RustSparks({ originRef, onIgnite }, ref) {
  const trailsRef = useRef<HTMLCanvasElement>(null)
  const lettersRef = useRef<HTMLCanvasElement>(null)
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
    /** Fewer sparks on a narrow hero, and thrown less far. */
    let density = 1
    let vigor = 1
    let dark = true
    let heat: string[] = []
    let tone = DARK_ARC
    let smoke: HTMLCanvasElement | null = null
    let beadGlow: HTMLCanvasElement | null = null
    let sparks: Spark[] = []
    let trails: Trail[] = []
    let puffs: Puff[] = []
    let surfaces: Surface[] = []
    /** The weld of the letters, painted over the word while the arc runs its strokes and the bead behind it cools. */
    let letters: WeldOverlay | null = null
    /** Seconds into the weld of the letters; below 0 while the arc catches. */
    let clock = 0
    /** Where the arc is on the word, from its top-left corner. */
    let onWord = { x: 0, y: 0 }
    /** The word, faded out under the letters while they are painted, and its fade. */
    let weldedWord: HTMLElement | null = null
    let wordFade: Animation | null = null
    /** The weld CSS sweeps across the word where the letters are not painted, while it runs. */
    let weld: Animation | null = null
    /** Whether the arc has broken. */
    let broken = false
    /** Where the arc burns. */
    let arcX = 0
    let arcY = 0
    /** Seconds since the arc first touched the word; 0 if it never did. */
    let arcAge = 0
    let lit = false
    /** The arc's brightness in this frame: 0 when it is out, around 1 as it burns. */
    let arcLight = 0
    /** The light the arc casts on the hero, which follows it more steadily. */
    let castLight = 0
    /** What is left of the flash the arc breaks with, from 1 down. */
    let pop = 0
    /** How unsteady the arc is, from 0 to 1, and the spikes it crackles with: both hold for `FLICKER` seconds. */
    let crackle = 0.5
    let spikes: { angle: number; length: number }[] = []
    let flickerIn = 0
    let smokeIn = 0
    /** The size of the arc's light, which follows the size of the word. */
    let reach = 1
    /** Drops the arc owes from the last frame. */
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
      tone = dark ? DARK_ARC : LIGHT_ARC
      smoke = paintSmoke(tone.smoke)
      beadGlow = paintGlow(tone.bead)
      letters?.retheme()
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
      vigor = Math.min(Math.max(width / 1000, 0.62), 1)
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
        bounces = 1,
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
        bounces,
        phase: random(0, Math.PI * 2),
        path: trail ? [x, y] : null,
      })
    }

    /**
     * A drop of molten metal leaves the weld: up and out to either side, then
     * down. Most are fine and burn out in the air; the heavy ones last to the
     * panel below and bounce on it.
     */
    const spatter = (x: number, y: number, push = 1, delay = 0) => {
      const heavy = Math.random() < 0.3
      const side = Math.random() < 0.5 ? -1 : 1
      throwSpark(
        x + random(-2, 2),
        y + random(-2, 2),
        // From nearly straight up to just below level.
        -Math.PI / 2 + side * (0.12 + 1.5 * Math.random() ** 0.85),
        (heavy ? random(170, 400) : 150 + 560 * Math.random() ** 2) *
          push *
          vigor,
        heavy ? random(0.9, 1.6) : random(0.3, 0.85),
        {
          width: heavy ? random(1.3, 1.9) : random(0.7, 1.2),
          forks: !heavy && Math.random() < 0.12,
          bounces: heavy ? 2 : 1,
          delay,
        },
      )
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

    /** A spark bursts into a few smaller ones before it goes out. */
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

    /** The glow of the finished weld, behind the page. */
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

    /** The arc is never steady: many times a second it dims, spits or throws out a spike. */
    const flicker = (elapsed: number) => {
      flickerIn -= elapsed
      if (flickerIn > 0) return
      flickerIn = FLICKER
      crackle = Math.random() < 0.08 ? random(0, 0.2) : random(0.35, 1)
      spikes = Array.from({ length: 5 }, () => ({
        angle: random(0, Math.PI * 2),
        length: random(12, 46),
      }))
    }

    /** The size of the arc's light for a word of this height. */
    const reachOf = (word: { height: number }) =>
      Math.min(Math.max(word.height / 72, 0.55), 1.1)

    /** The arc breaks: a last crackle leaves the weld and the hero lights up. */
    const breakArc = () => {
      if (broken) return
      broken = true
      lit = false
      const word = locateWord()
      if (word && !reducedMotion.matches) {
        measureSurfaces()
        if (!arcAge) {
          // The arc never burned here: the weld was over before the script
          // arrived. It breaks where it would have left the word.
          reach = reachOf(word)
          arcX = word.left + word.width
          arcY = word.top + word.height * 0.53
        }
        pop = 1
        for (let index = 0; index < BREAK_COUNT * density; index++) {
          // Most leave at once and a few a moment later: a burst blooms.
          spatter(arcX, arcY, 1.3, BREAK_BLOOM * Math.random() ** 2)
        }
        for (let index = 0; index < 18 * density; index++) {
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

    /** How far the weld has got, in widths of the word (`--rust-welded`); NaN once it is over, or where it cannot be read. */
    const readWeld = () => {
      const element = originRef.current
      if (!element || weld?.playState !== 'running') return Number.NaN
      return (
        parseFloat(
          getComputedStyle(element).getPropertyValue('--rust-welded'),
        ) / 100
      )
    }

    /** Moves the arc to where the weld has got to, and throws what it gives off in one frame. */
    const followArc = (elapsed: number, along: number) => {
      const word = locateWord()
      // Off the end of the word, or in a browser that cannot say how far the weld is.
      if (!word || !(along < 1)) {
        breakArc()
        return
      }
      reach = reachOf(word)
      // The weld runs from left to right in every language. A welder's hand
      // weaves a little as it travels.
      arcX = word.left + word.width * Math.max(along, 0)
      arcY = word.top + word.height * (0.53 + 0.045 * Math.sin(arcAge * 38))
      // The arc catches as the weld reaches the word.
      if (along < 0) return
      arcAge += elapsed
      const wasLit = lit
      lit = isLit(arcAge)
      if (lit) burn(elapsed, !wasLit)
    }

    /** Moves the arc along the strokes of the letters to where it is this far into their weld, and throws what it gives off in one frame. */
    const followLetters = (elapsed: number) => {
      const word = locateWord()
      if (!letters || !word || clock >= letters.plan.duration) {
        breakArc()
        return
      }
      reach = reachOf(word)
      const at = arcAt(letters.plan, Math.max(clock, 0))
      onWord = at
      arcX = word.left + at.x
      arcY = word.top + at.y
      arcAge += elapsed
      const wasLit = lit
      // The arc catches on the second touch, then lifts only between strokes.
      lit = clock < 0 ? isLit(arcAge) : at.burning
      if (lit) burn(elapsed, !wasLit)
    }

    /** The arc burns where it is for one frame: it spits as it catches, throws spatter and gives off smoke. */
    const burn = (elapsed: number, catches: boolean) => {
      if (catches) {
        for (let index = 0; index < 9 * density; index++) spatter(arcX, arcY)
      }
      owed += SPATTER_RATE * density * elapsed * (0.4 + 1.2 * crackle)
      for (; owed >= 1; owed--) spatter(arcX, arcY)

      smokeIn -= elapsed
      if (smokeIn <= 0) {
        smokeIn = SMOKE_EVERY
        puffs.push({
          x: arcX + random(-4, 4),
          y: arcY - 4,
          vx: random(-8, 14),
          vy: -random(42, 78),
          age: 0,
          life: random(1.8, 2.8),
          size: random(30, 54) * reach,
          turn: random(0, Math.PI * 2),
        })
      }
    }

    /** The light the arc casts on the hero, behind the page: wide, dim and steadier than the arc. */
    const drawCast = () => {
      const radius = 560 * reach * (1 + 0.4 * pop)
      const cast = trailContext.createRadialGradient(
        arcX,
        arcY,
        0,
        arcX,
        arcY,
        radius,
      )
      const strength = (dark ? 0.26 : 0.16) * castLight
      cast.addColorStop(0, `rgba(${tone.cast}, ${strength})`)
      cast.addColorStop(0.3, `rgba(${tone.cast}, ${strength * 0.36})`)
      cast.addColorStop(1, `rgba(${tone.cast}, 0)`)
      trailContext.globalAlpha = 1
      trailContext.fillStyle = cast
      trailContext.fillRect(
        arcX - radius,
        arcY - radius,
        radius * 2,
        radius * 2,
      )
    }

    /** The bead glows behind the page as it cools: brightest where the arc has just been. */
    const drawBead = (front: number) => {
      const word = locateWord()
      if (!word || !(front > 0)) return
      const radius = word.height * 0.62
      const y = word.top + word.height * 0.55
      trailContext.globalAlpha = 1
      for (let index = 0; index < BEAD_POINTS; index++) {
        const along = (index + 0.5) / BEAD_POINTS
        const since = front - along
        if (since < 0) break
        const glow = Math.max(0, 1 - since / BEAD_COOLS) ** 2
        if (glow < 0.02) continue
        const x = word.left + word.width * along
        const gradient = trailContext.createRadialGradient(
          x,
          y,
          0,
          x,
          y,
          radius,
        )
        gradient.addColorStop(
          0,
          `rgba(${tone.bead}, ${glow * (dark ? 0.2 : 0.1)})`,
        )
        gradient.addColorStop(1, `rgba(${tone.bead}, 0)`)
        trailContext.fillStyle = gradient
        trailContext.fillRect(x - radius, y - radius, radius * 2, radius * 2)
      }
    }

    /** The bead glows behind the letters as it cools: brightest where the arc has just been. */
    const drawLetterBead = () => {
      const word = locateWord()
      if (!word || !letters || !beadGlow) return
      const radius = word.height * 0.42
      const strength = dark ? 0.09 : 0.045
      for (const { points, times } of letters.plan.passes) {
        if (times[0] > clock) break
        for (let index = 0; index < times.length; index += BEAD_STRIDE) {
          const since = clock - times[index]
          if (since < 0) break
          if (since > BEAD_GLOWS) continue
          trailContext.globalAlpha = (1 - since / BEAD_GLOWS) ** 2 * strength
          trailContext.drawImage(
            beadGlow,
            word.left + points[index * 2] - radius,
            word.top + points[index * 2 + 1] - radius,
            radius * 2,
            radius * 2,
          )
        }
      }
    }

    /** Paints the letters as they are now, until the last of the bead has cooled. */
    const paintLetters = () => {
      if (!letters) return
      if (clock >= letters.plan.duration + WELD_COOLS) {
        finishLetters()
        return
      }
      letters.paint(clock, onWord, arcLight)
    }

    /**
     * The weld of the letters is over: the word comes back, in the rusted
     * metal CSS paints it once its sweep is cancelled and the canvas ended
     * on, as the canvas fades out. The two place a glyph a fraction of a
     * pixel apart on some screens: they cross-fade rather than trade places.
     */
    const finishLetters = (fade = true) => {
      const done = letters
      if (!done) return
      letters = null
      const word = weldedWord
      const hidden = wordFade
      weldedWord = null
      wordFade = null
      word?.style.removeProperty('--rust-welded')
      const canvas = lettersRef.current
      if (!fade || !canvas || !word) {
        hidden?.cancel()
        done.clear()
        return
      }
      const timing: KeyframeAnimationOptions = {
        duration: 400,
        easing: 'ease-out',
        fill: 'forwards',
      }
      const showing = word.animate([{ opacity: 0 }, { opacity: 1 }], timing)
      hidden?.cancel()
      const fading = canvas.animate([{ opacity: 1 }, { opacity: 0 }], timing)
      fading.onfinish = () => {
        done.clear()
        fading.cancel()
        showing.cancel()
      }
    }

    /** Smoke rises off the weld and spreads; it shows by the light that falls on it. */
    const drawSmoke = (elapsed: number) => {
      for (let index = puffs.length - 1; index >= 0; index--) {
        const puff = puffs[index]
        puff.age += elapsed
        if (puff.age >= puff.life || !smoke) {
          puffs[index] = puffs[puffs.length - 1]
          puffs.pop()
          continue
        }
        const spent = puff.age / puff.life
        puff.x +=
          (puff.vx + Math.sin(puff.turn + puff.age * 2.2) * 10) * elapsed
        puff.y += puff.vy * elapsed
        puff.vy *= Math.exp(-0.45 * elapsed)
        const radius = puff.size * (0.4 + 1.7 * spent ** 0.7)
        // The arc lights it from below while it burns; once it is out, little is left to see it by.
        const near = Math.exp(
          -Math.hypot(puff.x - arcX, puff.y - arcY) / (200 * reach),
        )
        const shown =
          (dark ? SMOKE_DARK : SMOKE_LIGHT) *
          Math.min(1, spent * 5) *
          (1 - spent) ** 1.4 *
          (0.3 + 1.5 * Math.min(arcLight, 1.3) * near)
        trailContext.globalAlpha = Math.min(shown, 0.2)
        trailContext.drawImage(
          smoke,
          puff.x - radius,
          puff.y - radius,
          radius * 2,
          radius * 2,
        )
      }
    }

    /**
     * The arc, in front of the page: a white core, the bloom and the halo
     * around it, the streak a lens draws through a point that bright, and the
     * spikes it crackles with.
     */
    const drawArc = () => {
      const context = sparkContext
      const light = Math.min(arcLight, 1)
      const haloRadius = 150 * reach * (1 + 0.5 * pop)
      const halo = context.createRadialGradient(
        arcX,
        arcY,
        0,
        arcX,
        arcY,
        haloRadius,
      )
      halo.addColorStop(0, `rgba(${tone.halo}, ${0.34 * light})`)
      halo.addColorStop(1, `rgba(${tone.halo}, 0)`)
      context.globalAlpha = 1
      context.fillStyle = halo
      context.fillRect(
        arcX - haloRadius,
        arcY - haloRadius,
        haloRadius * 2,
        haloRadius * 2,
      )

      const bloomRadius = (30 + 16 * crackle) * reach * (1 + 0.6 * pop)
      const bloom = context.createRadialGradient(
        arcX,
        arcY,
        0,
        arcX,
        arcY,
        bloomRadius,
      )
      bloom.addColorStop(0, `rgba(${tone.core}, ${light})`)
      bloom.addColorStop(0.2, `rgba(${tone.bloom}, ${0.82 * light})`)
      bloom.addColorStop(1, `rgba(${tone.bloom}, 0)`)
      context.fillStyle = bloom
      context.fillRect(
        arcX - bloomRadius,
        arcY - bloomRadius,
        bloomRadius * 2,
        bloomRadius * 2,
      )

      const length = (150 + 130 * crackle) * reach * (0.5 + arcLight * 0.6)
      const streak = context.createLinearGradient(
        arcX - length,
        0,
        arcX + length,
        0,
      )
      streak.addColorStop(0, `rgba(${tone.bloom}, 0)`)
      streak.addColorStop(0.5, `rgba(${tone.bloom}, ${0.6 * light})`)
      streak.addColorStop(1, `rgba(${tone.bloom}, 0)`)
      context.fillStyle = streak
      context.fillRect(arcX - length, arcY - 0.75, length * 2, 1.5)
      context.globalAlpha = 0.22
      context.fillRect(arcX - length * 0.55, arcY - 2.5, length * 1.1, 5)
      context.globalAlpha = 1

      context.strokeStyle = `rgba(${tone.bloom}, ${0.55 * light})`
      context.lineWidth = 0.9
      context.beginPath()
      for (const spike of spikes) {
        context.moveTo(arcX, arcY)
        context.lineTo(
          arcX + Math.cos(spike.angle) * spike.length * reach,
          arcY + Math.sin(spike.angle) * spike.length * reach,
        )
      }
      context.stroke()

      context.fillStyle = `rgba(${tone.core}, ${light})`
      context.beginPath()
      context.arc(arcX, arcY, (2.4 + 1.8 * crackle) * reach, 0, Math.PI * 2)
      context.fill()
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

      const front = weld ? readWeld() : Number.NaN
      const welding = (weld !== null || letters !== null) && !broken
      if (welding || pop > 0) flicker(elapsed)
      if (letters) {
        clock += elapsed
        if (!letters.update()) {
          // The word can no longer be painted over: CSS shows it welded.
          finishLetters(false)
          breakArc()
        } else if (!broken) {
          followLetters(elapsed)
        }
      } else if (welding) {
        followArc(elapsed, front)
      }
      // The sweep is over once the bead has cooled.
      if (Number.isNaN(front)) weld = null
      const burning = (weld !== null || letters !== null) && !broken
      if (burning) {
        arcLight = lit ? 0.62 + 0.6 * crackle : 0
      } else {
        // The flash the arc breaks with dies away.
        pop *= Math.exp(-elapsed * 5.5)
        if (pop < 0.02) pop = 0
        arcLight = pop * (1.2 + 0.5 * crackle)
      }
      const casting = burning ? (lit ? 0.85 + 0.15 * crackle : 0) : pop * 1.4
      castLight += (casting - castLight) * (1 - Math.exp(-elapsed * 16))
      if (castLight < 0.01 && casting === 0) castLight = 0

      for (const context of [trailContext, sparkContext]) {
        context.setTransform(scale, 0, 0, scale, 0, 0)
        context.clearRect(0, 0, width, height)
        // Light adds up on a dark page; on a light one a spark is a mark of rust.
        context.globalCompositeOperation = dark ? 'lighter' : 'source-over'
        context.lineCap = 'round'
        context.lineJoin = 'round'
      }
      if (castLight > 0) drawCast()
      if (letters) drawLetterBead()
      else if (weld) drawBead(front)
      drawSmoke(elapsed)

      const trailColor = heat[Math.round(HEAT_STEPS * 0.55)]
      trailContext.lineWidth = TRAIL_WIDTH
      trailContext.strokeStyle = trailColor
      const trailAlpha = dark ? 0.15 : 0.13
      // A spark over the word is drawn behind the page with the trails, so the
      // word reads through its own shower.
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
              if (spark.bounces > 0 && spark.vy > 90) {
                // It lands, loses most of its speed and skips on. A heavy
                // drop splashes the first time it lands.
                if (spark.bounces > 1 && Math.random() < 0.6) {
                  for (let drop = 0; drop < 2; drop++) {
                    throwSpark(
                      spark.x,
                      surface.top - 1,
                      -Math.PI / 2 + random(-1.1, 1.1),
                      random(90, 230),
                      random(0.18, 0.4),
                      { width: spark.width * 0.55, bounces: 0 },
                    )
                  }
                }
                spark.bounces -= 1
                spark.y = surface.top - (spark.y - surface.top) * 0.35
                spark.vy *= -random(0.28, 0.46)
                spark.vx *= 0.75
                spark.life = Math.min(spark.life, spark.age + random(0.3, 0.7))
              } else {
                // It comes to rest on the panel and goes out there.
                spark.y = surface.top - spark.width / 2
                spark.vy = 0
                spark.weight = 0
                spark.drag = 7
                spark.life = Math.min(spark.life, spark.age + random(0.2, 0.55))
              }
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
          24,
        )
        const shimmer = 0.8 + 0.2 * Math.sin(spark.phase + spark.age * 46)
        const alpha = Math.min(1, warmth * 2.4) * shimmer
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

      if (arcLight > 0) drawArc()
      paintLetters()

      trailContext.globalAlpha = 1
      sparkContext.globalAlpha = 1
      if (
        weld ||
        letters ||
        castLight > 0 ||
        sparks.length > 0 ||
        trails.length > 0 ||
        puffs.length > 0
      ) {
        schedule()
      } else {
        lastFrameAt = 0
      }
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
          150 + 430 * Math.random() ** 1.5,
          random(0.45, 1),
          { width: random(0.8, 1.4), forks: Math.random() < 0.2 },
        )
      }
      schedule()
    }

    const onMotionChange = () => {
      if (!reducedMotion.matches) return
      sparks = []
      trails = []
      puffs = []
      pop = 0
      if (letters) {
        finishLetters(false)
        breakArc()
      }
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

    // The weld starts once the headline is in its final typeface. Its CSS
    // sweep waits out a delay sized for a page that is slow to hydrate: while
    // it waits, the arc takes over and runs over the letters themselves.
    // Where they cannot be painted, it skips what is left of the delay and
    // follows the sweep; once the sweep is under way, it follows it from there.
    let cancelled = false
    void Promise.resolve(document.fonts?.ready).then(async () => {
      if (cancelled) return
      const word = originRef.current
      const sweep = reducedMotion.matches ? null : findWeld(word)
      if (!word || !sweep) {
        breakArc()
        return
      }
      const delay = Number(sweep.effect?.getComputedTiming().delay ?? 0)
      const waiting = () =>
        sweep.playState !== 'finished' && Number(sweep.currentTime ?? 0) < delay
      const canvas = lettersRef.current
      if (canvas && waiting()) {
        const overlay = await createWeldOverlay(
          word,
          canvas,
          sparkCanvas,
        ).catch(() => null)
        if (cancelled) return
        if (overlay && waiting() && !reducedMotion.matches) {
          // The word keeps the color it has while the sweep waits, and fades
          // out over the canvas, painted the same.
          word.style.setProperty('--rust-welded', '-12%')
          sweep.cancel()
          letters = overlay
          weldedWord = word
          clock = -TOUCHES[1]
          overlay.paint(clock, onWord, 0)
          wordFade = word.animate([{ opacity: 1 }, { opacity: 0 }], {
            duration: 160,
            fill: 'forwards',
          })
          schedule()
          return
        }
      }
      weld = sweep
      if (waiting()) sweep.currentTime = delay
      schedule()
    })

    return () => {
      cancelled = true
      disposed = true
      finishLetters(false)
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
      {/* The letters while they are welded, laid over the word (rust-weld-overlay.ts). */}
      <canvas
        ref={lettersRef}
        className="pointer-events-none absolute left-0 top-0 z-[1]"
        aria-hidden
      />
      <canvas
        ref={sparksRef}
        className="pointer-events-none absolute inset-x-0 top-0 z-[2] h-[min(100%,62rem)] w-full"
        aria-hidden
      />
    </>
  )
})

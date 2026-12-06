import {
  planWeld,
  smoothStroke,
  stampWeldTimes,
  thin,
  traceStrokes,
  type WeldPlan,
} from '@/lib/marketing/rust-weld'

/** Seconds the arc spends running over the letters, lifts aside. */
const DRAWS = 1.75
/** Seconds the arc is lifted between two strokes of one letter, and between two letters. */
const GAP = 0.05
const LETTER_GAP = 0.09
/** The pool spreads from the arc's path at this many CSS pixels a second. */
const SPREAD = 110
/** The size, in pixels, at which letters are thinned to their centre lines, whatever the size of the type. */
const TRACE_SIZE = 72
/** Seconds after the arc has passed it that a point of the bead takes to cool to rusted metal. */
export const WELD_COOLS = 1.35
/** The colors a point of the bead goes through as it cools, at seconds after the arc has passed it (`--rust-weld-*` in styles.css). */
const HEAT: [number, string][] = [
  [0, '--rust-weld-arc'],
  [0.08, '--rust-weld-pool'],
  [0.22, '--rust-weld-yellow'],
  [0.42, '--rust-weld-orange'],
  [0.7, '--rust-weld-red'],
  [1, '--rust-weld-dull'],
  [WELD_COOLS, ''],
]
/** Heat is looked up this many times per second of cooling. */
const HEAT_RATE = 240
/** The rusted metal (`.rust-metal-text` in styles.css): its gradient's angle and stops. */
const METAL_ANGLE = 174
const METAL: [number, string][] = [
  [0.22, '--rust-metal-1'],
  [0.44, '--rust-metal-2'],
  [0.66, '--rust-metal-3'],
  [0.86, '--rust-metal-4'],
]

type Rgba = [number, number, number, number]

/** The word as it is laid out: its box, each glyph's left edge on the baseline, and its type. */
type Layout = {
  rect: DOMRect
  glyphs: { char: string; left: number }[]
  baseline: number
  font: string
  fontSize: number
}

export type WeldOverlay = {
  /** The path of the arc, in CSS pixels from the word's top-left corner. */
  readonly plan: WeldPlan
  /** Lays the weld out again where the word has changed size or place; false where it cannot be. */
  update: () => boolean
  /** Paints the word as it is `clock` seconds into the weld, lit by an arc at `arc` (word coordinates) that shines with `light`. */
  paint: (clock: number, arc: { x: number; y: number }, light: number) => void
  /** Reads its colors again, for a change of theme. */
  retheme: () => void
  clear: () => void
}

function canvasOf(width: number, height: number) {
  const canvas = document.createElement('canvas')
  canvas.width = Math.max(width, 1)
  canvas.height = Math.max(height, 1)
  return canvas.getContext('2d', { willReadFrequently: true })
}

/** The image a CSS `url(...)` value points at, once it can be drawn. */
async function loadImage(value: string): Promise<HTMLImageElement | null> {
  const start = value.indexOf('url(')
  const end = value.lastIndexOf(')')
  if (start < 0 || end <= start) return null
  let url = value.slice(start + 4, end).trim()
  const quote = url[0]
  if ((quote === '"' || quote === "'") && url.endsWith(quote)) {
    url = url.slice(1, -1)
  }
  const image = new Image()
  image.src = url
  try {
    await image.decode()
    return image.naturalWidth > 0 ? image : null
  } catch {
    return null
  }
}

/** The word's glyphs where the page has laid them out, with the cursor CSS draws after them where it is part of the word. */
function measure(word: HTMLElement): Layout | null {
  const text = Array.from(word.childNodes).find(
    (node): node is Text =>
      node.nodeType === Node.TEXT_NODE && Boolean(node.textContent?.trim()),
  )
  if (!text) return null
  const style = getComputedStyle(word)
  const range = document.createRange()
  const glyphs: Layout['glyphs'] = []
  for (let index = 0; index < text.data.length; index++) {
    range.setStart(text, index)
    range.setEnd(text, index + 1)
    glyphs.push({
      char: text.data[index],
      left: range.getBoundingClientRect().left,
    })
  }
  const cursor = word.querySelector<HTMLElement>('.heading-cursor')
  if (cursor) {
    const content = getComputedStyle(cursor, '::after').content
    if (content.length > 2 && content.startsWith('"')) {
      glyphs.push({
        char: content.slice(1, -1),
        left: cursor.getBoundingClientRect().left,
      })
    }
  }
  // An empty inline block sits on the baseline.
  const marker = document.createElement('span')
  marker.style.cssText =
    'display:inline-block;width:0;height:0;vertical-align:baseline'
  word.append(marker)
  const baseline = marker.getBoundingClientRect().bottom
  marker.remove()
  return {
    rect: word.getBoundingClientRect(),
    glyphs,
    baseline,
    font: `${style.fontStyle} ${style.fontWeight} ${style.fontSize} ${style.fontFamily}`,
    fontSize: parseFloat(style.fontSize),
  }
}

/** Fills the glyphs in black, `scale` pixels to a CSS pixel, from a corner at `originX`, `originY` in the viewport. */
function drawGlyphs(
  context: CanvasRenderingContext2D,
  layout: Layout,
  scale: number,
  originX: number,
  originY: number,
) {
  context.setTransform(scale, 0, 0, scale, 0, 0)
  context.font = layout.font
  context.direction = 'ltr'
  context.textAlign = 'left'
  context.textBaseline = 'alphabetic'
  context.fillStyle = '#000'
  for (const glyph of layout.glyphs) {
    context.fillText(
      glyph.char,
      glyph.left - originX,
      layout.baseline - originY,
    )
  }
}

/**
 * The weld of the word "Rust" painted pixel by pixel, in a canvas laid over
 * it (`canvas`, positioned in the box of `frame`) while the word itself is
 * hidden. Each pixel shows the word's color until the arc reaches it, then
 * the arc's white, and cools through yellow, orange and a dull red to the
 * rusted metal the word is painted in by CSS once the weld is over, so that
 * the canvas can go without a trace.
 *
 * Null where the page cannot be painted this way: the hero then keeps the
 * weld CSS sweeps across the word.
 */
export async function createWeldOverlay(
  word: HTMLElement,
  canvas: HTMLCanvasElement,
  frame: HTMLElement,
): Promise<WeldOverlay | null> {
  const context = canvas.getContext('2d')
  const probe = canvasOf(1, 1)
  if (!context || !probe) return null
  const style = getComputedStyle(word)
  const grain = await Promise.all([
    loadImage(style.getPropertyValue('--rust-pits')),
    loadImage(style.getPropertyValue('--rust-flecks')),
  ])
  if (grain.some((image) => !image)) return null

  const colorOf = (value: string): Rgba => {
    probe.clearRect(0, 0, 1, 1)
    probe.fillStyle = 'transparent'
    if (value) probe.fillStyle = value
    probe.fillRect(0, 0, 1, 1)
    const [r, g, b, a] = probe.getImageData(0, 0, 1, 1).data
    return [r, g, b, a / 255]
  }

  let plan: WeldPlan = { passes: [], duration: 0 }
  let layout: Layout | null = null
  /** Where the word's box is in the canvas, in CSS pixels. */
  let offsetX = 0
  let offsetY = 0
  let scale = 1
  let width = 0
  let height = 0
  let coverage = new Uint8Array(0)
  let weldAt: Float32Array = new Float32Array(0)
  let covered = new Int32Array(0)
  let metal = new Uint8ClampedArray(0)
  let image: ImageData | null = null
  let foreground: Rgba = [0, 0, 0, 1]
  let glare: Rgba = [255, 255, 255, 1]
  /** Premultiplied heat, `HEAT_RATE` steps a second. */
  let heat = new Float32Array(0)
  /** The word's size and place in the frame when it was laid out. */
  let laidOut = ''

  /** The rusted metal of `.rust-metal-text`, pixel for pixel: its gradient, then the pits and the flecks over it. */
  const paintMetal = () => {
    const paint = canvasOf(width, height)
    if (!paint || !layout) return
    const boxX = offsetX * scale
    const boxY = offsetY * scale
    const boxWidth = layout.rect.width * scale
    const boxHeight = layout.rect.height * scale
    const angle = (METAL_ANGLE * Math.PI) / 180
    const dx = Math.sin(angle)
    const dy = -Math.cos(angle)
    const half = (Math.abs(boxWidth * dx) + Math.abs(boxHeight * dy)) / 2
    const centerX = boxX + boxWidth / 2
    const centerY = boxY + boxHeight / 2
    const gradient = paint.createLinearGradient(
      centerX - dx * half,
      centerY - dy * half,
      centerX + dx * half,
      centerY + dy * half,
    )
    const current = getComputedStyle(word)
    for (const [stop, name] of METAL) {
      gradient.addColorStop(stop, current.getPropertyValue(name).trim())
    }
    paint.fillStyle = gradient
    paint.fillRect(0, 0, width, height)
    // Tiles drawn at the screen's resolution, from the word's corner.
    for (const tile of grain) {
      if (!tile) continue
      const side = Math.round(tile.naturalWidth * scale)
      const tileContext = canvasOf(side, side)
      if (!tileContext) continue
      tileContext.drawImage(tile, 0, 0, side, side)
      const pattern = paint.createPattern(tileContext.canvas, 'repeat')
      if (!pattern) continue
      pattern.setTransform(new DOMMatrix([1, 0, 0, 1, boxX, boxY]))
      paint.fillStyle = pattern
      paint.fillRect(0, 0, width, height)
    }
    metal = paint.getImageData(0, 0, width, height).data
  }

  const retheme = () => {
    const current = getComputedStyle(word)
    foreground = colorOf(current.getPropertyValue('--foreground').trim())
    glare = colorOf(current.getPropertyValue('--rust-weld-light').trim())
    const stops = HEAT.map(([at, name]): [number, Rgba] => {
      const [r, g, b, a] = name
        ? colorOf(current.getPropertyValue(name).trim())
        : ([0, 0, 0, 0] as Rgba)
      return [at, [r * a, g * a, b * a, a]]
    })
    const steps = Math.ceil(WELD_COOLS * HEAT_RATE) + 1
    heat = new Float32Array(steps * 4)
    for (let step = 0, stop = 0; step < steps; step++) {
      const at = step / HEAT_RATE
      while (stop < stops.length - 2 && at > stops[stop + 1][0]) stop++
      const [fromAt, from] = stops[stop]
      const [toAt, to] = stops[stop + 1]
      const amount = Math.min(Math.max((at - fromAt) / (toAt - fromAt), 0), 1)
      for (let channel = 0; channel < 4; channel++) {
        heat[step * 4 + channel] =
          from[channel] + (to[channel] - from[channel]) * amount
      }
    }
    paintMetal()
  }

  const keyOf = (rect: DOMRect, frameRect: DOMRect) =>
    [
      rect.width,
      rect.height,
      rect.left - frameRect.left,
      rect.top - frameRect.top,
    ]
      .map((value) => value.toFixed(2))
      .join()

  const build = () => {
    const measured = measure(word)
    if (!measured?.glyphs.length || !(measured.fontSize > 0)) return false
    layout = measured
    const frameRect = frame.getBoundingClientRect()
    const { rect } = measured
    scale = Math.min(window.devicePixelRatio || 1, 3)
    // The canvas sits on the pixel grid, at the word's corner or just before it.
    const left = Math.floor((rect.left - frameRect.left) * scale) / scale
    const top = Math.floor((rect.top - frameRect.top) * scale) / scale
    const originX = frameRect.left + left
    const originY = frameRect.top + top
    offsetX = rect.left - originX
    offsetY = rect.top - originY
    width = Math.ceil((rect.right - originX) * scale)
    height = Math.ceil((rect.bottom - originY) * scale)
    if (width < 1 || height < 1) return false

    // The centre lines, traced from the letters drawn at a size that thins well.
    const traceScale = Math.min(
      Math.max(TRACE_SIZE / measured.fontSize, 1),
      2.5,
    )
    const pad = 4
    const traceWidth = Math.ceil(rect.width * traceScale) + pad * 2
    const traceHeight = Math.ceil(rect.height * traceScale) + pad * 2
    const trace = canvasOf(traceWidth, traceHeight)
    if (!trace) return false
    drawGlyphs(
      trace,
      measured,
      traceScale,
      rect.left - pad / traceScale,
      rect.top - pad / traceScale,
    )
    const traced = trace.getImageData(0, 0, traceWidth, traceHeight).data
    const mask = new Uint8Array(traceWidth * traceHeight)
    for (let index = 0; index < mask.length; index++) {
      mask[index] = traced[index * 4 + 3] > 127 ? 1 : 0
    }
    const strokes = traceStrokes(
      thin({ data: mask, width: traceWidth, height: traceHeight }),
      Math.max(3, measured.fontSize * traceScale * 0.07),
    ).map((stroke) => ({
      part: stroke.part,
      points: smoothStroke(stroke.points, 2).map(
        (value) => (value - pad) / traceScale,
      ),
    }))
    plan = planWeld(strokes, {
      duration: DRAWS,
      gap: GAP,
      partGap: LETTER_GAP,
      step: 0.5,
    })
    if (!plan.passes.length) return false

    // The letters at the screen's resolution, and when each pixel is welded.
    const glyphs = canvasOf(width, height)
    if (!glyphs) return false
    drawGlyphs(glyphs, measured, scale, originX, originY)
    const drawn = glyphs.getImageData(0, 0, width, height).data
    coverage = new Uint8Array(width * height)
    const inked: number[] = []
    for (let index = 0; index < coverage.length; index++) {
      coverage[index] = drawn[index * 4 + 3]
      if (coverage[index]) inked.push(index)
    }
    covered = Int32Array.from(inked)
    weldAt = stampWeldTimes(coverage, width, height, plan, {
      scale,
      offsetX,
      offsetY,
      spread: SPREAD,
    })

    canvas.width = width
    canvas.height = height
    canvas.style.left = `${left}px`
    canvas.style.top = `${top}px`
    canvas.style.width = `${width / scale}px`
    canvas.style.height = `${height / scale}px`
    image = context.createImageData(width, height)
    retheme()
    laidOut = keyOf(rect, frameRect)
    return true
  }

  const paint = (
    clock: number,
    arc: { x: number; y: number },
    light: number,
  ) => {
    if (!image || !layout) return
    const { data } = image
    const arcX = (arc.x + offsetX) * scale
    const arcY = (arc.y + offsetY) * scale
    const radius = layout.fontSize * 0.5 * scale
    const shine = Math.min(light, 1) * 0.75
    for (let index = 0; index < covered.length; index++) {
      const pixel = covered[index]
      const at = pixel * 4
      const since = clock - weldAt[pixel]
      let r: number
      let g: number
      let b: number
      if (since < 0) {
        r = foreground[0]
        g = foreground[1]
        b = foreground[2]
      } else if (since >= WELD_COOLS) {
        r = metal[at]
        g = metal[at + 1]
        b = metal[at + 2]
      } else {
        const step = Math.floor(since * HEAT_RATE) * 4
        const keep = 1 - heat[step + 3]
        r = heat[step] + metal[at] * keep
        g = heat[step + 1] + metal[at + 1] * keep
        b = heat[step + 2] + metal[at + 2] * keep
      }
      if (shine > 0) {
        // The letters around the arc catch its light.
        const x = (pixel % width) - arcX
        const y = Math.floor(pixel / width) - arcY
        const near = 1 - Math.sqrt(x * x + y * y) / radius
        if (near > 0) {
          const amount = near * near * shine
          r += (glare[0] - r) * amount
          g += (glare[1] - g) * amount
          b += (glare[2] - b) * amount
        }
      }
      data[at] = r
      data[at + 1] = g
      data[at + 2] = b
      data[at + 3] = coverage[pixel]
    }
    context.putImageData(image, 0, 0)
  }

  if (!build()) return null
  return {
    get plan() {
      return plan
    },
    update: () => {
      const frameRect = frame.getBoundingClientRect()
      if (keyOf(word.getBoundingClientRect(), frameRect) === laidOut) {
        return true
      }
      return build()
    },
    paint,
    retheme,
    clear: () => {
      context.clearRect(0, 0, canvas.width, canvas.height)
    },
  }
}

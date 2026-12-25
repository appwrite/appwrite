import type { RewindCard, RewindRing } from './card'
import {
  APPWRITE_MARK,
  PRODUCT_ART,
  STAMP_ART,
  WORDMARK,
  WORDMARK_CURSOR,
} from './card-art'
import type { RewindFormatId, RewindStampId, RewindTone } from './types'

export const CARD_CORNER = 25
const CARD_LINK = 'appwrite.io/rewind'

export interface CardLayout {
  /** The grid the image is drawn on, on screen and in the file. */
  width: number
  height: number
  /** Pixels per grid unit in the file. */
  scale: number
  /** How much bigger than on the portrait card the text is. */
  zoom: number
  /** What is left inside the margins. */
  area: { x: number; y: number; width: number; height: number }
}

/** One card, laid out again for every place people post it. */
export const CARD_LAYOUTS: Record<RewindFormatId, CardLayout> = {
  card: {
    width: 540,
    height: 675,
    scale: 4,
    zoom: 1,
    area: { x: 32, y: 34, width: 476, height: 609 },
  },
  // Apps cover the top and bottom of a story with their own controls.
  story: {
    width: 540,
    height: 960,
    scale: 3,
    zoom: 1.08,
    area: { x: 32, y: 92, width: 476, height: 780 },
  },
  landscape: {
    width: 1200,
    height: 675,
    scale: 2.4,
    zoom: 1.34,
    area: { x: 48, y: 48, width: 1104, height: 579 },
  },
}

/** The wide card at the size social networks show it. */
export const SHARED_CARD = {
  width: CARD_LAYOUTS.landscape.width,
  height: CARD_LAYOUTS.landscape.height,
}

/** How the ring is seen, for the 3D scene and for the text inside it. */
export const CARD_RING = {
  rotation: [-0.62, 0.42, 0.1] as [number, number, number],
  distance: 13.6,
  fov: 36,
}

interface CardTone {
  /** Evenly spaced from the top left to the bottom right. */
  background: string[]
  border: string
  text: string
  muted: string
  /** Foil on the big value and the tier, brightest in the middle. */
  foil: string[]
  cursor: string
  /** Shares of the traffic, and moments on the ring. */
  accent: string
  stamp: string
  stampInk: string
}

export const CARD_TONES: Record<RewindTone, CardTone> = {
  ink: {
    background: ['#232328', '#151517'],
    border: '#38383f',
    text: '#fafafa',
    muted: '#a8a8b3',
    foil: ['#fafafa'],
    cursor: '#fd366e',
    accent: '#fd366e',
    stamp: '#fd366e',
    stampInk: '#ffffff',
  },
  gold: {
    background: ['#1f1a0b', '#0b0904'],
    border: '#8a6a1f',
    text: '#fff4d1',
    muted: '#c9ab62',
    foil: ['#b8791a', '#ffe9a3', '#e0a02a', '#fff1c2', '#b8791a'],
    cursor: '#f0b429',
    accent: '#fff4d1',
    stamp: '#f0b429',
    stampInk: '#1a1306',
  },
  platinum: {
    background: ['#ffffff', '#c3c8d3', '#f4f6fa', '#a9b0bf', '#dfe3ea'],
    border: '#ffffff',
    text: '#101116',
    muted: '#474b57',
    foil: ['#101116'],
    cursor: '#fd366e',
    accent: '#101116',
    stamp: '#101116',
    stampInk: '#ffffff',
  },
  blueprint: {
    background: ['#ffffff', '#f7f3f6'],
    border: '#e6dfe3',
    text: '#19191c',
    muted: '#6b6b76',
    foil: ['#fd366e'],
    cursor: '#fd366e',
    accent: '#19191c',
    stamp: '#fd366e',
    stampInk: '#ffffff',
  },
}

const DISPLAY = '"Aeonik Pro", "Inter", system-ui, sans-serif'
const BODY =
  '-apple-system, BlinkMacSystemFont, "Inter", "Segoe UI", sans-serif'

export async function loadCardFonts(): Promise<void> {
  await Promise.all([
    document.fonts.load('500 46px "Aeonik Pro"'),
    document.fonts.load('400 17px "Inter"'),
    document.fonts.load('600 17px "Inter"'),
  ]).catch(() => undefined)
}

export function drawStamp(
  context: CanvasRenderingContext2D,
  id: RewindStampId,
  x: number,
  y: number,
  size: number,
  fill: string,
  ink: string,
) {
  const { shape, icon } = STAMP_ART[id]
  const outline = new Path2D(shape.path)
  context.save()
  context.translate(x, y)
  context.scale(size / 72, size / 72)
  context.lineCap = 'round'
  context.lineJoin = 'round'
  context.fillStyle = fill
  context.fill(outline)
  context.strokeStyle = ink
  context.save()
  context.translate(36, 36)
  context.scale(0.87, 0.87)
  context.translate(-36, -36)
  context.globalAlpha = 0.45
  context.lineWidth = 1.2
  context.stroke(outline)
  context.restore()
  context.translate(22, 22)
  context.scale(1.17, 1.17)
  context.lineWidth = 1.9
  context.stroke(new Path2D(icon))
  context.restore()
}

/** Foil runs across whatever it covers, at the angle of the sheen. */
function foil(
  context: CanvasRenderingContext2D,
  stops: string[],
  x: number,
  y: number,
  width: number,
  height: number,
) {
  if (stops.length === 1) return stops[0]
  const gradient = context.createLinearGradient(x, y + height, x + width, y)
  stops.forEach((stop, index) =>
    gradient.addColorStop(index / (stops.length - 1), stop),
  )
  return gradient
}

function paintBack(
  context: CanvasRenderingContext2D,
  tone: RewindTone,
  { width, height }: CardLayout,
  isRounded: boolean,
) {
  const colors = CARD_TONES[tone]
  const corner = isRounded ? CARD_CORNER : 0
  context.beginPath()
  context.roundRect(0, 0, width, height, corner)
  context.clip()
  const base = context.createLinearGradient(0, 0, width, height)
  colors.background.forEach((color, index, { length }) =>
    base.addColorStop(index / (length - 1), color),
  )
  context.fillStyle = base
  context.fillRect(0, 0, width, height)
  if (tone === 'blueprint') {
    context.strokeStyle = 'rgba(253, 54, 110, 0.1)'
    context.lineWidth = 1
    context.beginPath()
    for (let x = 27; x < width; x += 27) {
      context.moveTo(x, 0)
      context.lineTo(x, height)
    }
    for (let y = 27; y < height; y += 27) {
      context.moveTo(0, y)
      context.lineTo(width, y)
    }
    context.stroke()
  }
  if (isRounded) {
    context.strokeStyle = colors.border
    context.lineWidth = 2
    context.beginPath()
    context.roundRect(0, 0, width, height, corner)
    context.stroke()
  }
}

function fitText(
  context: CanvasRenderingContext2D,
  text: string,
  width: number,
  sizes: { from: number; to: number; font: (size: number) => string },
) {
  let size = sizes.from
  context.font = sizes.font(size)
  while (size > sizes.to && context.measureText(text).width > width) {
    size -= 1
    context.font = sizes.font(size)
  }
  if (context.measureText(text).width <= width) return text
  let short = text
  while (short && context.measureText(`${short}...`).width > width) {
    short = short.slice(0, -1)
  }
  return `${short.trimEnd()}...`
}

const display = (size: number) => `500 ${size}px ${DISPLAY}`
const body = (size: number) => `400 ${size}px ${BODY}`
const strong = (size: number) => `600 ${size}px ${BODY}`

/** One line of text that shrinks, then shortens, to stay in its place. */
function line(
  context: CanvasRenderingContext2D,
  text: string,
  x: number,
  y: number,
  width: number,
  font: (size: number) => string,
  from: number,
  to = from * 0.8,
) {
  const fitted = fitText(context, text, width, { from, to, font })
  context.fillText(fitted, x, y)
  return context.measureText(fitted).width
}

const LINE = 31
const STAT_ROW = 78
const STATS_PER_ROW = 3
const HEADER = 34
const FOOTER = 20
const GAP = 24
/** The ring leaves this much of its square empty on each side. */
const RING_INSET = { left: 0.11, right: 0.115, top: 0.09, bottom: 0.085 }
const PRODUCTS_WIDTH = 168

interface CardPlan {
  ring: { x: number; y: number; size: number }
  name: { x: number; y: number; width: number }
  products: { x: number; bottom: number; width: number }
  /** Across the card, or in a column next to the ring. */
  stats: {
    x: number
    y: number
    width: number
    rows: number
    isColumn: boolean
  }
  stamps: { x: number; y: number; width: number }
  footer: { x: number; y: number; width: number }
}

/** Fits the ring into the space that everything switched on leaves. */
function planCard(card: RewindCard): CardPlan {
  const { zoom, area } = CARD_LAYOUTS[card.format]
  const right = area.x + area.width
  const bottom = area.y + area.height
  const hasProducts = card.products.rows.length > 0
  const others = Math.max(0, card.stats.length - 1)
  const stampsHeight = card.stamps.length
    ? card.stamps.length < 3
      ? 58
      : 80
    : 0
  const ringIn = (box: {
    left: number
    right: number
    top: number
    bottom: number
  }) => {
    const { left, right: end, top, bottom: low } = RING_INSET
    const size = Math.min(
      (box.right - box.left) / (1 - left - end),
      (box.bottom - box.top) / (1 - top - low),
    )
    return {
      // Against the right edge when something sits next to it.
      x: box.right - size * (1 - end),
      y: (box.top + box.bottom) / 2 - size * (top + (1 - top - low) / 2),
      size,
    }
  }
  const footer = { x: area.x, y: bottom - FOOTER * zoom, width: area.width }

  if (card.format === 'landscape') {
    const text = 390
    const start = area.x + text + 44
    const stampsY = bottom - stampsHeight * zoom
    const low = stampsHeight ? stampsY - 26 * zoom : bottom
    const statsWidth = 190
    const hasStats = others > 0
    const ring = ringIn({
      left: start,
      right: hasStats ? right - statsWidth - 34 : right,
      top: area.y - 14,
      bottom: low - 4,
    })
    const rows = Math.min(3, others)
    if (!hasStats) ring.x = (start + right) / 2 - ring.size / 2
    return {
      ring,
      name: { x: area.x, y: area.y + (HEADER + 26) * zoom, width: text },
      products: {
        x: area.x,
        bottom: footer.y - 30 * zoom,
        width: text,
      },
      stats: {
        x: right - statsWidth,
        y: (area.y + low) / 2 - ((rows * STAT_ROW - 18) * zoom) / 2,
        width: statsWidth,
        rows,
        isColumn: true,
      },
      stamps: { x: start, y: stampsY, width: right - start },
      footer: { ...footer, width: text },
    }
  }

  const nameY = area.y + (HEADER + (card.format === 'story' ? 28 : 14)) * zoom
  // Next to the products the ring clears the lines under the name on the side.
  // In the middle of the card it has to start below them.
  const below = card.project ? 120 : 102
  const top =
    nameY + (hasProducts ? (card.format === 'story' ? 92 : 54) : below) * zoom
  const stack = (rows: number) => {
    let y = footer.y
    const stampsY = stampsHeight ? (y -= (stampsHeight + GAP) * zoom) : y
    const statsY = rows ? (y -= (rows * STAT_ROW - 18 + GAP) * zoom) : y
    return { stampsY, statsY, low: y - 20 * zoom }
  }
  const least = (hasProducts ? 300 : 320) * zoom
  // A second row with one or two in it looks unfinished.
  const wanted = others > 4 ? 2 : Math.min(1, others)
  const rows = wanted === 2 && stack(2).low - top < least ? 1 : wanted
  const { stampsY, statsY, low } = stack(rows)
  const ring = ringIn({
    left: area.x + (hasProducts ? PRODUCTS_WIDTH * zoom : 0),
    right: right + 10,
    top,
    bottom: low,
  })
  if (!hasProducts) ring.x = area.x + area.width / 2 - ring.size / 2
  return {
    ring,
    name: { x: area.x, y: nameY, width: area.width },
    products: {
      x: area.x,
      bottom: low - 2 * zoom,
      width: ring.x + ring.size * RING_INSET.left - area.x - 14,
    },
    stats: { x: area.x, y: statsY, width: area.width, rows, isColumn: false },
    stamps: { x: area.x, y: stampsY, width: area.width },
    footer,
  }
}

/** The square the 3D ring is drawn into. */
export const cardRingSlot = (card: RewindCard) => planCard(card).ring

/** Breaks a label in two where the halves come out most even. */
function halves(text: string): string[] {
  const words = text.split(' ')
  if (words.length < 2) return [text]
  const breaks = words
    .slice(1)
    .map((_, index) => [
      words.slice(0, index + 1).join(' '),
      words.slice(index + 1).join(' '),
    ])
  return breaks.reduce((best, entry) =>
    Math.max(...entry.map((part) => part.length)) <
    Math.max(...best.map((part) => part.length))
      ? entry
      : best,
  )
}

export function paintCardFront(
  context: CanvasRenderingContext2D,
  card: RewindCard,
) {
  const colors = CARD_TONES[card.tone]
  const { zoom, area } = CARD_LAYOUTS[card.format]
  const plan = planCard(card)
  const [hero, ...others] = card.stats
  const isWide = card.format === 'landscape'
  context.save()
  context.textBaseline = 'alphabetic'

  /** Draws in the units of the portrait card, from a corner. */
  const part = (x: number, y: number, paint: () => void) => {
    context.save()
    context.translate(x, y)
    context.scale(zoom, zoom)
    paint()
    context.restore()
  }

  part(area.x, area.y, () => {
    context.save()
    context.translate(0.7, 26)
    context.scale(0.375, 0.375)
    context.fillStyle = colors.text
    for (const letter of WORDMARK) {
      context.save()
      context.translate(letter.x, 0)
      context.fill(new Path2D(letter.path))
      context.restore()
    }
    context.translate(WORDMARK_CURSOR.x, WORDMARK_CURSOR.y)
    context.fillStyle = colors.cursor
    context.fill(new Path2D(WORDMARK_CURSOR.path))
    context.restore()
  })
  part(area.x + area.width - 33 * zoom, area.y, () => {
    context.scale(33 / 24.45, 33 / 24.45)
    context.fillStyle = colors.text
    for (const path of APPWRITE_MARK) context.fill(new Path2D(path))
  })

  part(plan.name.x, plan.name.y, () => {
    const room = plan.name.width / zoom
    context.fillStyle = colors.text
    context.letterSpacing = '-0.025em'
    line(context, card.name || card.tagline, -1, 37, room, display, 46, 26)
    context.letterSpacing = '0px'
    // The lines below share their width with the top of the ring.
    const narrow = isWide ? room : Math.min(room, 215)
    context.fillStyle = foil(context, colors.foil, 0, 48, 90, 18)
    context.font = strong(17)
    context.fillText(card.tierLabel, 0, 65)
    const used = context.measureText(card.tierLabel).width + 8
    context.fillStyle = colors.muted
    if (card.name) {
      line(context, card.tagline, used, 65, narrow - used, body, 17, 13)
    }
    line(context, card.since, 0, 88, narrow, body, 14, 12)
    if (card.project) {
      context.fillStyle = colors.text
      line(context, card.project, 0, 110, narrow, strong, 14, 12)
    }
  })

  // The hole of the ring, a little off the middle because the ring is tilted.
  if (hero || !card.stats.length) {
    const { ring } = plan
    context.save()
    context.translate(ring.x + ring.size * 0.484, ring.y + ring.size * 0.513)
    context.scale(ring.size / 385, ring.size / 385)
    context.textAlign = 'center'
    const value = hero?.value ?? card.fallback
    context.letterSpacing = '-0.03em'
    const fitted = fitText(context, value, 142, {
      from: 78,
      to: 34,
      font: display,
    })
    const label = hero ? hero.label : ''
    context.font = strong(15)
    context.letterSpacing = '0px'
    const lines =
      context.measureText(label).width > 128 ? halves(label) : [label]
    context.letterSpacing = '-0.03em'
    fitText(context, value, 142, { from: 78, to: 34, font: display })
    const base = !label ? 26 : lines.length > 1 ? 8 : 14
    const wide = context.measureText(fitted).width
    context.fillStyle = foil(
      context,
      colors.foil,
      -wide / 2,
      base - 56,
      wide,
      56,
    )
    context.fillText(fitted, 0, base)
    context.letterSpacing = '0px'
    context.fillStyle = colors.text
    context.font = strong(15)
    lines.forEach((entry, index) =>
      context.fillText(entry, 0, base + 25 + index * 19),
    )
    context.restore()
  }

  const rows = card.products.rows.slice(0, 4)
  if (rows.length) {
    const height = 20 + rows.length * LINE
    part(plan.products.x, plan.products.bottom - height * zoom, () => {
      const room = plan.products.width / zoom
      context.fillStyle = colors.muted
      line(context, card.products.title, 0, 11, room, body, 13)
      rows.forEach((row, index) => {
        const y = 20 + LINE * index
        const base = y + LINE - 11
        if (row.id) {
          context.save()
          context.translate(0, base - 12.5)
          context.scale(15 / 24, 15 / 24)
          context.strokeStyle = colors.text
          context.lineCap = context.lineJoin = 'round'
          context.lineWidth = 2.2
          context.stroke(new Path2D(PRODUCT_ART[row.id]))
          context.restore()
        }
        const inset = row.id ? 22 : 0
        const share = row.percent === null ? 0 : 44
        context.fillStyle = colors.text
        context.textAlign = 'left'
        line(context, row.label, inset, base, room - inset - share, strong, 15)
        // A rule under each product, filled up to its share.
        context.globalAlpha = 0.24
        context.fillRect(0, y + LINE - 4, room, 2)
        context.globalAlpha = 1
        if (row.percent !== null) {
          context.textAlign = 'right'
          context.font = display(17)
          context.fillText(`${row.percent}%`, room, base)
          context.fillStyle = colors.accent
          context.fillRect(0, y + LINE - 5, (room * row.percent) / 100, 4)
        }
      })
      context.textAlign = 'left'
    })
  }

  const { stats } = plan
  const columns = stats.isColumn ? 1 : STATS_PER_ROW
  part(stats.x, stats.y, () => {
    const step = stats.width / zoom / columns
    others.slice(0, stats.rows * columns).forEach((stat, index) => {
      const x = (index % columns) * step
      const y = Math.floor(index / columns) * STAT_ROW
      context.fillStyle = colors.text
      context.letterSpacing = '-0.03em'
      line(context, stat.value, x, y + 30, step - 14, display, 36, 20)
      context.letterSpacing = '0px'
      context.fillStyle = colors.muted
      line(context, stat.label, x, y + 54, step - 14, body, 15, 12)
    })
  })

  part(plan.stamps.x, plan.stamps.y, () => {
    const { stamps } = card
    const { stamp: fill, stampInk: ink } = colors
    const width = plan.stamps.width / zoom
    // One or two leave room to say what they are for.
    if (stamps.length < 3) {
      const step = width / stamps.length
      const room = step - 80
      stamps.forEach((stamp, index) => {
        const x = step * index
        const { left } = STAMP_ART[stamp.id].shape
        drawStamp(context, stamp.id, x - (left * 56) / 72, 0, 56, fill, ink)
        context.fillStyle = colors.text
        line(context, stamp.name, x + 68, 25, room, strong, 16)
        context.fillStyle = colors.muted
        const text = stamp.description
        context.font = body(14)
        const parts =
          context.measureText(text).width > room ? halves(text) : [text]
        parts.forEach((entry, at) =>
          line(context, entry, x + 68, 44 + at * 16, room, body, 14, 12),
        )
      })
      return
    }
    // Each stamp sits over the middle of its name. The outer two reach the
    // edges of the card's content, and the middles are evenly apart.
    const room = width / stamps.length - 8
    const widthOf = ({ name }: { name: string }) => {
      fitText(context, name, room, { from: 14, to: 11, font: body })
      return Math.max(52, Math.min(room, context.measureText(name).width))
    }
    const first = widthOf(stamps[0]) / 2
    const last = width - widthOf(stamps[stamps.length - 1]) / 2
    context.textAlign = 'center'
    stamps.forEach((stamp, index) => {
      const x = first + ((last - first) * index) / (stamps.length - 1)
      drawStamp(context, stamp.id, x - 28, 0, 56, fill, ink)
      context.fillStyle = colors.text
      line(context, stamp.name, x, 76, room, body, 14, 11)
    })
    context.textAlign = 'left'
  })

  part(plan.footer.x, plan.footer.y, () => {
    context.fillStyle = colors.muted
    line(context, CARD_LINK, 0, 16, plan.footer.width / zoom, body, 14)
  })
  context.restore()
}

export function paintCardBack(
  context: CanvasRenderingContext2D,
  card: RewindCard,
  { isRounded }: { isRounded: boolean },
) {
  context.save()
  paintBack(context, card.tone, CARD_LAYOUTS[card.format], isRounded)
  context.restore()
}

/** The finished card as a PNG in the shape they picked. */
export async function renderCardImage(
  card: RewindCard,
  drawRing: (size: number) => CanvasImageSource | null,
  /** Stands in for the ring when there is no 3D to draw it. */
  paintRing?: (context: CanvasRenderingContext2D) => void,
  /** Pixels wide, when it isn't for printing or keeping. */
  outputWidth?: number,
): Promise<Blob> {
  await loadCardFonts()
  const { width, height, ...layout } = CARD_LAYOUTS[card.format]
  const scale = outputWidth ? outputWidth / width : layout.scale
  const canvas = document.createElement('canvas')
  canvas.width = Math.round(width * scale)
  canvas.height = Math.round(height * scale)
  const context = canvas.getContext('2d')
  if (!context) throw new Error('Canvas is not available')
  context.scale(scale, scale)
  paintCardBack(context, card, { isRounded: false })
  const slot = cardRingSlot(card)
  const ring = drawRing(Math.round(slot.size * scale))
  if (ring) context.drawImage(ring, slot.x, slot.y, slot.size, slot.size)
  else paintRing?.(context)
  paintCardFront(context, card)
  return new Promise((resolve, reject) =>
    canvas.toBlob(
      (blob) =>
        blob ? resolve(blob) : reject(new Error('Could not encode the card')),
      'image/png',
    ),
  )
}

/** The year ring without 3D, for browsers that have no WebGL. */
export function paintFlatRing(
  context: CanvasRenderingContext2D,
  ring: RewindRing,
  card: RewindCard,
): void {
  const colors = CARD_TONES[card.tone]
  const slot = cardRingSlot(card)
  const heights = new Map(ring.events)
  context.save()
  context.translate(slot.x + slot.size / 2, slot.y + slot.size / 2)
  context.scale(slot.size / 465, slot.size / 465)
  context.lineWidth = 1.6
  for (let day = 0; day < 365; day++) {
    const isLived = day >= ring.arrive && day <= ring.today
    const event = heights.get(day)
    context.save()
    context.rotate((day / 365) * Math.PI * 2)
    context.globalAlpha = isLived ? 1 : 0.25
    context.strokeStyle = event ? colors.accent : colors.muted
    context.beginPath()
    context.moveTo(0, -140)
    context.lineTo(0, -154 - (event ?? 0) * 30)
    context.stroke()
    context.restore()
  }
  context.restore()
}

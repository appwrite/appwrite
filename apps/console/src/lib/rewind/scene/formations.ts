import { Color, Euler, Quaternion, Vector3 } from 'three'
import aeonikBlack from '@/assets/fonts/aeonik-pro/AeonikPro-Black.woff2?url'
import type { RewindRing } from '../card'
import { CARD_RING } from '../card-canvas'
import { addDays, DAY_MS } from '../dates'
import type { RewindAppId, RewindDay, RewindShare, RewindTone } from '../types'
import type { Formation, FormationOptions } from './formation'
import { BASE, view } from './base'
import { landPoints } from './land'
import { noise, Pieces, PINK, type PieceLook } from './pieces'
import {
  createBackGlow,
  createCrowd,
  createGlobe,
  createTiles,
  crowdPoint,
  globePoint,
  TILE_CORNER,
  TILE_DEPTH,
  type CrowdPerson,
  type TileSpec,
} from './props'

const v = (x: number, y: number, z: number) => new Vector3(x, y, z)
const STILL = new Quaternion()
const UP = v(0, 1, 0)
const turn = (x: number, y: number, z: number) =>
  new Quaternion().setFromEuler(new Euler(x, y, z))
/** Slabs are thin in Y; these stand them up thin in X or Z. */
const THIN_X = turn(0, 0, Math.PI / 2)
const THIN_Z = turn(Math.PI / 2, 0, 0)

interface ToneLooks {
  base: PieceLook
  dim: PieceLook
  lit: PieceLook
}

const TONES: Record<RewindTone, ToneLooks> = {
  ink: {
    base: { color: new Color('#b9b9c6'), metal: 0.72 },
    dim: { color: new Color('#8f8f9d'), metal: 0.45, glow: 0.1 },
    lit: { color: new Color(PINK), metal: 0.25, glow: 0.42 },
  },
  gold: {
    base: { color: new Color('#f0b429'), metal: 0.85 },
    dim: { color: new Color('#6b5015'), metal: 0.85 },
    lit: { color: new Color('#ffe9a3'), metal: 0.25, glow: 0.45 },
  },
  platinum: {
    base: { color: new Color('#d5d8e2'), metal: 0.95 },
    dim: { color: new Color('#a4aab8'), metal: 0.8 },
    lit: { color: new Color(PINK), metal: 0.1, glow: 0.35 },
  },
  blueprint: {
    base: { color: new Color(PINK), metal: 0 },
    dim: { color: new Color('#f5bccc'), metal: 0 },
    lit: { color: new Color('#19191c'), metal: 0 },
  },
}

const STACK: PieceLook = { color: new Color('#a9a9ba'), metal: 0.82 }
const STACK_DIM: PieceLook = { color: new Color('#5a5a68'), metal: 0.6 }
const STACK_HOT: PieceLook = { color: new Color(PINK), metal: 0.1, glow: 0.7 }

const DAYS = 365

let letterFont: Promise<string> | null = null

/** The heaviest Aeonik Pro isn't on the page, so the numerals load it here. */
export function loadLetterFont(): Promise<string> {
  letterFont ??= new FontFace('Rewind Numerals', `url(${aeonikBlack})`)
    .load()
    .then((face) => {
      document.fonts.add(face)
      return 'Rewind Numerals'
    })
    .catch(() => 'Aeonik Pro')
  return letterFont
}

/** Slices of a word: one run per filled stretch of each column. */
function lettering(
  text: string,
  font: string,
  height: number,
  columns: number,
) {
  const canvas = document.createElement('canvas')
  const context = canvas.getContext('2d', { willReadFrequently: true })
  if (!context) return { runs: [], pitch: 1 }
  const size = 300
  context.font = `900 ${size}px "${font}"`
  canvas.width = Math.ceil(context.measureText(text).width) + 8
  canvas.height = size * 1.1
  context.font = `900 ${size}px "${font}"`
  context.fillStyle = '#fff'
  context.fillText(text, 4, size * 0.85)
  const { data } = context.getImageData(0, 0, canvas.width, canvas.height)
  const scale = height / (size * 0.72)
  const runs: { x: number; y: number; height: number }[] = []
  for (let column = 0; column < columns; column++) {
    const x = Math.floor(((column + 0.5) / columns) * canvas.width)
    let start = -1
    for (let y = 0; y <= canvas.height; y++) {
      const on = y < canvas.height && data[(y * canvas.width + x) * 4 + 3] > 120
      if (on && start < 0) start = y
      if (!on && start >= 0) {
        if (y - start > 5) {
          runs.push({
            x: (x - canvas.width / 2) * scale,
            y: (size * 0.49 - (start + y) / 2) * scale,
            height: (y - start) * scale,
          })
        }
        start = -1
      }
    }
  }
  return { runs, pitch: (canvas.width * scale) / columns }
}

export function yearFormation(
  font: string,
  { phone }: FormationOptions,
): Formation {
  const height = 2.75
  let columns = 190
  let letters = lettering('2026_', font, height, columns)
  while (letters.runs.length > DAYS) {
    columns -= 2
    letters = lettering('2026_', font, height, columns)
  }
  const { runs, pitch } = letters
  const floor = Math.min(...runs.map((run) => run.y - run.height / 2))
  const right = runs[runs.length - 1].x
  const slabs = new Pieces(runs.length)
  const { base, lit } = TONES.ink
  runs.forEach((run, index) => {
    const jitter = noise(index)
    const isCursor =
      run.y + run.height / 2 < floor + height * 0.24 &&
      run.x > right - height * 0.95
    slabs.add(
      v(run.x, run.y, (jitter - 0.5) * 0.5),
      THIN_X,
      v(run.height, pitch * 0.52, 0.62 + jitter * 0.5),
      0.05,
      isCursor ? lit : base,
    )
  })
  return {
    ...BASE,
    slabs,
    fit: { at: 'bottom' },
    view: phone
      ? view([-2.6, 1.5, 15.5], [0.25, -0.1, 0], 41, [0, 84])
      : view([-3.4, 1.7, 12.6], [0, -0.1, 0], 34, [22, -120]),
  }
}

/** Days this small grow taller without lighting up. */
export const RING_QUIET = 0.3

/** One slab per day of the year. */
function ringPieces(ring: RewindRing, tone: RewindTone, radius = 2.55) {
  const looks = TONES[tone]
  const events = new Map<number, number>()
  for (const [day, size] of ring.events) {
    events.set(day, Math.max(size, events.get(day) ?? 0))
  }
  const slabs = new Pieces(DAYS)
  for (let day = 0; day < DAYS; day++) {
    const angle = Math.PI / 2 - (day / DAYS) * Math.PI * 2
    const event = events.get(day) ?? 0
    const isOn = day >= ring.arrive && day <= ring.today
    const isArrival = day === ring.arrive && ring.arrive > 0
    const length = isArrival ? 1.75 : isOn ? 0.62 + event * 1.05 : 0.26
    const distance = radius + length / 2
    slabs.add(
      v(
        Math.cos(angle) * distance,
        Math.sin(angle) * distance,
        isArrival ? 0.1 : 0,
      ),
      turn(0, 0, angle),
      v(length, 0.021, isArrival ? 0.7 : isOn ? 0.42 + event * 0.35 : 0.12),
      0.03,
      isArrival || (event > RING_QUIET && isOn)
        ? looks.lit
        : isOn
          ? looks.base
          : looks.dim,
    )
  }
  return slabs
}

export function ringTip(ring: RewindRing, day: number, radius = 2.55) {
  const angle = Math.PI / 2 - (day / DAYS) * Math.PI * 2
  const event = Math.max(
    0,
    ...ring.events.map(([at, size]) => (at === day ? size : 0)),
  )
  const length =
    day === ring.arrive && ring.arrive > 0 ? 1.75 : 0.62 + event * 1.05
  return v(
    Math.cos(angle) * (radius + length + 0.12),
    Math.sin(angle) * (radius + length + 0.12),
    0,
  )
}

export function ringFormation(
  ring: RewindRing,
  days: Record<string, number>,
  { phone }: FormationOptions,
): Formation {
  return {
    ...BASE,
    fit: { at: 'middle' },
    slabs: ringPieces(ring, 'ink'),
    rotation: [-0.62, 0.42, 0.1],
    push: [0, 0, 0.5, 0.62],
    reach: [0.85, 0.85, 1],
    light: [1.6, 0],
    view: phone
      ? view([0, 0, 14.8], [0, 0, 0], 34, [0, 4])
      : view([0, 0, 15.6], [0, 0, 0], 32, [280, -56]),
    anchors: {
      center: v(0, 0, 0),
      ...Object.fromEntries(
        Object.entries(days).map(([id, day]) => [id, ringTip(ring, day)]),
      ),
    },
  }
}

const CONFETTI: Record<RewindTone, string[]> = {
  ink: [PINK, PINK, '#fafafa', '#ff9dba', '#8b8b96'],
  gold: ['#f0b429', '#ffe9a3', '#b8791a', '#fff4d1', PINK],
  platinum: ['#ffffff', '#c3c8d3', '#eef0f5', '#8a92a3', PINK],
  blueprint: [PINK, '#ff9dba', '#ffffff', '#c9ccd8', PINK],
}

/** The year ring in the finish of the card, in a square around its middle. */
export function cardRingFormation(
  ring: RewindRing,
  tone: RewindTone,
  /** The start slide only celebrates once there is a project. */
  hasConfetti: boolean,
): Formation {
  const isStudio = tone === 'ink' || tone === 'blueprint'
  return {
    ...BASE,
    slabs: ringPieces(ring, tone),
    rotation: [...CARD_RING.rotation],
    push: [0, 0, 0.5, 0.62],
    reach: [0.85, 0.85, 1],
    env: isStudio ? 'studio' : 'neutral',
    exposure: isStudio ? 1 : tone === 'gold' ? 1.25 : 1.35,
    view: view([0, 0, CARD_RING.distance], [0, 0, 0], CARD_RING.fov, [0, 0]),
    confetti: hasConfetti ? CONFETTI[tone] : undefined,
  }
}

const SLICES = 20

function tileSlabs(tiles: TileSpec[], pieces: Pieces) {
  for (const tile of tiles) {
    const rotation = turn(...tile.rotation)
    const face = rotation.clone().multiply(THIN_Z)
    const depth = tile.size * TILE_DEPTH * 0.94
    const thick = (depth / SLICES) * 0.8
    for (let slice = 0; slice < SLICES; slice++) {
      const z = ((slice + 0.5) / SLICES - 0.5) * depth
      // The outer slices are smaller, following the bevel of the solid tile.
      const edge = Math.max(0, Math.abs(z) / depth - 0.34) / 0.16
      const side = tile.size * (0.985 - 0.085 * edge * edge)
      pieces.add(
        v(0, 0, z).applyQuaternion(rotation).add(tile.position),
        face,
        v(side, thick, side),
        tile.size * TILE_CORNER,
        tile.pink
          ? { color: new Color(PINK), metal: 0.1, glow: 0.18 }
          : { color: new Color('#3b3b46'), metal: 0.1 },
      )
    }
  }
}

export interface KitTile {
  id: string
  icon: TileSpec['icon']
  isGhost?: boolean
}

/** Products side by side. A ghost stands where the next one goes. */
export function kitFormation(
  kit: KitTile[],
  { phone }: FormationOptions,
): Formation {
  const count = kit.length
  const perRow = phone ? Math.min(count, count > 4 ? 3 : 2) : count
  const rows = Math.ceil(count / perRow)
  const size = phone
    ? count === 1
      ? 3
      : perRow === 2
        ? 2.1
        : 1.5
    : Math.min(3.1, 12.5 / (count * 1.32))
  const pitch = size * 1.32
  const hasGhost = kit.some((entry) => entry.isGhost)
  const anchors: Formation['anchors'] = {}
  const tiles = kit.map((entry, index): TileSpec => {
    const row = Math.floor(index / perRow)
    const inRow = Math.min(perRow, count - row * perRow)
    const side = (index % perRow) - (inRow - 1) / 2
    const position = v(
      side * pitch,
      ((rows - 1) / 2 - row) * pitch * 1.12,
      phone ? 0 : -Math.abs(side) * 0.16,
    )
    anchors[entry.id] = position.clone().add(v(0, -size / 2 - 0.08, 0))
    return {
      icon: entry.icon,
      pink: !hasGhost && index === 0,
      isGhost: entry.isGhost,
      size,
      position,
      rotation: [
        -0.06 + noise(index) * 0.08,
        side * -0.12 - 0.16,
        noise(index + 3) * 0.08 - 0.04,
      ],
    }
  })
  const slabs = new Pieces(count * SLICES)
  tileSlabs(
    tiles.filter((tile) => !tile.isGhost),
    slabs,
  )
  const ghost = tiles.find((tile) => tile.isGhost)
  return {
    ...BASE,
    slabs,
    covered: slabs.count,
    light: [2.2, 60],
    push: [0, 0, 0, 0],
    plane: 'none',
    props: () =>
      createTiles(tiles, {
        glow: ghost
          ? [size * 2.6, ghost.position.x, ghost.position.y, -0.6]
          : undefined,
      }),
    view: phone
      ? view([0, 0.4, 14.6], [0, 0, 0], 35, [0, 0])
      : view([-1.6, 2, 14.6], [0, 0, 0], 38, [0, 110]),
    anchors,
  }
}

/** Daily traffic: stacks for a month, one tall slab a day beyond that. */
export function columnsFormation(
  days: RewindDay[],
  { phone, tall }: FormationOptions,
): Formation {
  const isMonth = days.length <= 31
  const spacing = (phone ? 12.6 : 13.35) / days.length
  const height = phone ? 12.4 * tall - 1.6 : 3.5
  const peak = Math.max(1, ...days.map((day) => day.total))
  const sum = days.reduce((total, day) => total + day.total, 0)
  // Thicker slabs when most days are busy, so the swarm never runs out.
  const gap = Math.max(0.068, ((sum / peak) * height) / 640)
  const best = days.findIndex((day) => day.total === peak)
  const x = (index: number) => (index - (days.length - 1) / 2) * spacing
  const slabs = new Pieces(700)
  const anchors: Formation['anchors'] = {}
  days.forEach((day, index) => {
    const look = index === best ? STACK_HOT : day.total ? STACK : STACK_DIM
    const tall = (day.total / peak) * height
    if (isMonth) {
      const layers = Math.max(1, Math.round(tall / gap))
      for (let layer = 0; layer < layers; layer++) {
        slabs.add(
          v(x(index), layer * gap, 0),
          STILL,
          v(spacing * 0.72, gap * 0.65, 0.32),
          0.07,
          look,
        )
      }
    } else {
      const own = Math.max(0.05, tall)
      const isBest = index === best
      slabs.add(
        v(x(index), own / 2, 0),
        THIN_X,
        v(own, Math.max(isBest ? 0.05 : 0, spacing * 0.6), 0.5),
        0.02,
        look,
      )
    }
    anchors[`day-${index}`] = v(x(index), 0, 0.16)
  })
  anchors.best = v(x(best), height + 0.05, 0)
  return {
    ...BASE,
    fit: { at: 'middle', below: 34 },
    slabs,
    env: 'bright',
    // The only pink light is the one at the pointer.
    light: [2.2, 0],
    push: [0, 0, 0, 0],
    lamp: [0, 0, 0.7, 1.5],
    view: phone
      ? view([0, height / 2 + 1.4, 26], [0, height / 2 - 0.5, 0], 32, [0, 0])
      : view([0, 4.2, 26], [0, 1.6, 0], 20, [0, 140]),
    anchors,
  }
}

/** A calendar with one tile a day. Deploy days stand up, taller for more. */
export function calendarFormation(
  ships: RewindDay[],
  { from, to, today }: { from: Date; to: Date; today: Date },
  { phone, tall }: FormationOptions,
): Formation {
  const counts = new Map(
    ships.map((day) => [day.date.toDateString(), day.total]),
  )
  const length = Math.round((to.getTime() - from.getTime()) / DAY_MS) + 1
  const lead = from.getDay()
  const weeks = Math.ceil((lead + length) / 7)
  // A whole year is too wide for a phone, so it breaks into rows.
  const bands = phone && weeks > 30 ? (tall > 1.1 ? 3 : 2) : 1
  const perBand = Math.ceil(weeks / bands)
  const pitch = Math.min(phone ? 0.5 : 0.66, (phone ? 7.2 : 14.6) / perBand)
  const side = pitch * 0.82
  const isWide = perBand > 30
  const bandGap = bands > 2 ? 3.9 : 5.4
  const depth = (bands * 7 + (bands - 1) * bandGap) * pitch
  const slabs = new Pieces(length)
  const anchors: Formation['anchors'] = {}
  const lit: PieceLook = { color: new Color(PINK), metal: 0.1, glow: 0.45 }
  const past: PieceLook = { color: new Color('#6a6a78'), metal: 0.5 }
  const ahead: PieceLook = { color: new Color('#34343c'), metal: 0.4 }
  for (let index = 0; index < length; index++) {
    const date = addDays(from, index)
    const week = Math.floor((lead + index) / 7)
    const band = Math.floor(week / perBand)
    const x = ((week % perBand) - (perBand - 1) / 2) * pitch
    const top = band * pitch * (7 + bandGap) - depth / 2
    const count = counts.get(date.toDateString()) ?? 0
    const height = count
      ? pitch * (0.8 + Math.min(5, count) * (bands > 1 ? 0.24 : 0.42))
      : 0.05
    slabs.add(
      v(x, height / 2, top + (((lead + index) % 7) + 0.5) * pitch),
      STILL,
      v(side, height, side),
      pitch * 0.14,
      count ? lit : date > today ? ahead : past,
    )
    // A window that opens late in a month has no room for its name.
    if (date.getDate() === 1 || (index === 0 && date.getDate() < 16)) {
      anchors[`month-${date.getMonth()}`] = v(x, 0, top + 7.3 * pitch)
    }
  }
  return {
    ...BASE,
    fit: { at: 'middle', below: 34 },
    slabs,
    env: 'bright',
    light: [2.2, 40],
    push: [0, 0, 0, 0],
    lamp: [0, 0.7, 0, 1.5],
    plane: 'floor',
    view: phone
      ? view([0, 17, 7.6], [0, 0, 0.3], bands > 2 ? 31.5 : 29, [0, 0])
      : view([0, 11, 13], [0, 0, 0], isWide ? 33.5 : 34, [0, 108]),
    anchors,
  }
}

/** A crowd can only be read as people up to about this many. */
const CROWD = 1000
const RAKE = 0.2

/** Everyone who signed up, lit, with the people the next goal still waits for. */
export function crowdFormation(
  goal: number,
  progress: number,
  { phone, tall, lite }: FormationOptions,
): Formation {
  const count = Math.min(CROWD, goal)
  const [front, widen, spacing] =
    count <= 10
      ? phone
        ? [2, 1, 2.1]
        : [4, 2, 2.7]
      : count <= 100
        ? phone
          ? [5, 0.9, 1.15]
          : [10, 2, 1.36]
        : phone
          ? [12, 1, 0.5]
          : [24, 2, 0.6]
  const lit = Math.max(1, Math.round(progress * count))
  const people: CrowdPerson[] = []
  for (let row = 0; people.length < count; row++) {
    const size = Math.min(
      front + Math.round(row * widen),
      count - people.length,
    )
    // Every other row stands in the gaps of the one before.
    const shift = row % 2 ? 0.25 : -0.25
    const seats = Array.from({ length: size }, (_, i) => i - (size - 1) / 2)
    // The middle fills up first, so the edge of the lit group stays ragged.
    seats.sort((a, b) => Math.abs(a) - Math.abs(b))
    for (const seat of seats) {
      const index = people.length
      people.push({
        at: v(
          (seat + shift + (noise(index) - 0.5) * 0.24) * spacing,
          0,
          -(row + (noise(index + 0.4) - 0.5) * 0.24) * spacing * 0.94,
        ),
        size: spacing * (0.86 + noise(index + 0.7) * 0.12),
        turn: (noise(index + 0.2) - 0.5) * 0.5,
        isLit: index < lit,
      })
    }
  }
  const depth = -Math.min(...people.map((person) => person.at.z))
  // Raked like seats, so nobody disappears behind the front row.
  for (const { at } of people) {
    at.set(at.x, -at.z * RAKE, at.z + depth / 2)
  }

  const total = lite ? 9000 : 24_000
  const each = Math.floor(total / count)
  const grains = new Pieces(each * count)
  const pink = new Color(PINK)
  const grey = new Color('#4a4a56')
  const dot = Math.min(0.03, 0.05 * spacing)
  for (const person of people) {
    for (let i = 0; i < each; i++) {
      grains.add(
        crowdPoint(noise(i + 0.13), noise(i + 0.57))
          .applyAxisAngle(UP, person.turn)
          .multiplyScalar(person.size)
          .add(person.at),
        STILL,
        v(dot, dot, dot / 2),
        0,
        { color: person.isLit ? pink : grey, metal: 0, glow: 0.5 },
      )
    }
  }
  return {
    ...BASE,
    grains,
    env: 'soft',
    light: [2.4, 60],
    push: [0, 0, 0, 0],
    plane: 'none',
    props: () => createCrowd(people),
    // The longer the crowd, the closer its front row comes.
    view: phone
      ? view([0, 4.6 + Math.max(0, tall - 1) * 11, 15], [0, 1.2, 0], 34, [
          0,
          count > 100 ? -44 : 0,
        ])
      : view([0, 4.4, 15.5], [0, 1.4, 0], 40, [0, count > 100 ? 26 : 104]),
  }
}

/** The project floating over water that has just been touched. */
export function questFormation(
  icon: TileSpec['icon'],
  isPicked: boolean,
  { phone, lite }: FormationOptions,
): Formation {
  const edge = 6.2
  const grains = new Pieces(9000)
  const spacing = lite ? 1.35 : 1
  for (let radius = 0.5; radius < edge; radius += 0.095 * spacing) {
    const count = Math.round((radius * 2 * Math.PI) / (0.155 * spacing))
    const offset = noise(radius * 91) * Math.PI * 2
    for (let i = 0; i < count; i++) {
      const angle = offset + (i / count) * Math.PI * 2
      const rise = (r: number) =>
        Math.cos(r * 2.05 - 0.6) *
        0.62 *
        Math.exp(-r * 0.2) *
        Math.min(1, r / 0.9)
      const y = rise(radius)
      const slope = Math.atan((rise(radius + 0.05) - rise(radius - 0.05)) / 0.1)
      const size =
        (0.7 + noise(i + radius * 1000) * 0.5) *
        Math.min(1, Math.max(0, (edge - radius) / 3)) *
        spacing
      grains.add(
        v(Math.cos(angle) * radius, y, Math.sin(angle) * radius),
        turn(0, -angle, 0).multiply(turn(0, 0, slope)),
        v(0.052 * size, 0.024 * size, 0.088 * size),
        0,
        { color: new Color('#4d4d60'), metal: 0.35 },
      )
    }
  }
  const tile: TileSpec = {
    icon,
    pink: true,
    size: 2.7,
    position: v(0, 2.55, 0),
    rotation: [-0.12, -0.45, 0.07],
  }
  const slabs = new Pieces(SLICES)
  tileSlabs([tile], slabs)
  return {
    ...BASE,
    slabs,
    covered: slabs.count,
    grains,
    light: [2.2, 60],
    flow: [0, 1, 0],
    push: [0, 0.4, 0, 0],
    reach: [0.7, 1.2, 0.7],
    plane: 'floor',
    props: () =>
      createTiles([tile], { bob: 0.12, glow: [7, 0, 0.2, 0], twirl: isPicked }),
    view: phone
      ? view([0, 5.4, 14.6], [0, 1.1, 0], 38, [0, 0])
      : view([0, 5.4, 14.6], [0, 0.9, 0], 32, [318, 6]),
  }
}

type Point = [latitude: number, longitude: number]

/** Where the biggest countries are pinned, since their middle is empty land. */
const PINS: Record<string, Point> = {
  US: [39, -95],
  CA: [47, -80],
  RU: [55.7, 40],
  AU: [-33, 147],
  BR: [-18, -47],
  FR: [47, 2.5],
  ID: [-6.2, 106.8],
}

export function countryPoint(country: string): Point {
  const pin = PINS[country]
  if (pin) return pin
  const own = landPoints(16_000).filter((point) => point.country === country)
  if (!own.length) return [20, 0]
  return [
    own.reduce((sum, point) => sum + point.latitude, 0) / own.length,
    own.reduce((sum, point) => sum + point.longitude, 0) / own.length,
  ]
}

export interface GlobeSubject {
  /** Traffic by country, biggest first. */
  countries: RewindShare<string>[]
  home: { country: string; at: Point | null } | null
  /** The data center their project runs in. */
  region: Point | null
}

/** Their own map: countries lit by share, all lines leading to the data center. */
export function globeFormation(
  { countries, home, region }: GlobeSubject,
  { phone, lite }: FormationOptions,
): Formation {
  const radius = 2.9
  const land = landPoints(lite ? 16_000 : 30_000)
  const grains = new Pieces(land.length)
  const isWorld = countries.length > 1
  const lead = isWorld ? countries[0].id : (home?.country ?? '')
  const most = Math.max(1, countries[0]?.percent ?? 1)
  const strength = new Map(
    isWorld
      ? countries.map(({ id, percent }) => [
          id,
          Math.max(0.3, Math.sqrt(percent / most)),
        ])
      : [[lead, 1]],
  )
  const grey = new Color('#6d6d7b')
  const pink = new Color(PINK).multiplyScalar(1.18)
  const up = v(0, 0, 1)
  const grow = lite ? 1.25 : 1
  for (const point of land) {
    const share = strength.get(point.country) ?? 0
    const at = globePoint(
      point.latitude,
      point.longitude,
      radius * (1.004 + share * 0.014),
    )
    const size = (0.022 + share * 0.021) * grow
    grains.add(
      at,
      new Quaternion().setFromUnitVectors(up, at.clone().normalize()),
      v(size, size, size / 2),
      0,
      share
        ? { color: grey.clone().lerp(pink, share), metal: 0, glow: 0.6 }
        : { color: grey, metal: 0, glow: 0.55 },
    )
  }
  const homeAt = home ? (home.at ?? countryPoint(home.country)) : null
  const leadAt = isWorld ? countryPoint(lead) : (homeAt ?? [20, 0])
  const hub = region ?? homeAt ?? leadAt
  const places = isWorld
    ? countries
        .slice(0, 10)
        .map((share) => ({ id: share.id, at: countryPoint(share.id) }))
    : homeAt
      ? [{ id: 'home', at: homeAt }]
      : []
  const isFar = (at: Point) =>
    globePoint(...at, 1).distanceTo(globePoint(...hub, 1)) > 0.03
  // Turned so both ends of the most important line are in view.
  const middle = globePoint(...leadAt, 1).add(
    globePoint(...hub, 1).multiplyScalar(isWorld ? 0.6 : 0.95),
  )
  if (middle.length() < 0.2) middle.copy(globePoint(...leadAt, 1))
  middle.normalize()
  const latitude = Math.asin(middle.y)
  const theta = Math.atan2(middle.x, middle.z)
  // Within half a turn, so the globe never spins the long way round.
  const facing =
    ((((0.09 - theta) % (Math.PI * 2)) + Math.PI * 3) % (Math.PI * 2)) - Math.PI
  return {
    ...BASE,
    grains,
    light: [2.2, 60],
    push: [0, 0, 0, 0],
    plane: 'none',
    turns: true,
    spin: isWorld ? 0.035 : 0.012,
    ball: radius,
    rotation: [latitude * 0.78, facing, 0.08],
    props: () =>
      createGlobe({
        radius,
        home: hub,
        arcs: places.map((place) => place.at).filter(isFar),
      }),
    view: phone
      ? view([0, 0, 12.2], [0, 0, 0], 34, [0, 0])
      : view([0, 0, 13.2], [0, 0, 0], 32, [300, -14]),
    anchors: {
      hub: globePoint(...hub, radius * 1.03),
      ...Object.fromEntries(
        places.map(({ id, at }) => [id, globePoint(...at, radius * 1.03)]),
      ),
    },
  }
}

type Paint = (
  x: number,
  y: number,
  width: number,
  height: number,
  radius: number,
  /** Height off the screen, then how white and how pink, 0 to 255. */
  color: [number, number, number],
) => void

const SCREEN: [number, number, number] = [20, 30, 0]
const TEXT: [number, number, number] = [90, 235, 0]
const MUTED: [number, number, number] = [60, 125, 0]
const SOFT: [number, number, number] = [110, 190, 0]
const PANEL: [number, number, number] = [80, 85, 0]
const HOTSPOT: [number, number, number] = [150, 0, 255]
const HERO: [number, number, number] = [200, 0, 255]
const ON_HERO: [number, number, number] = [255, 255, 0]

const PHONE = { width: 3.7, height: 7.5, radius: 0.62 }
const WINDOW = { width: 8.2, height: 5.6, radius: 0.34 }

const SCREENS: Record<
  RewindAppId,
  { frame: typeof PHONE; paint: (paint: Paint, w: number, h: number) => void }
> = {
  mobile: {
    frame: PHONE,
    paint(box, w) {
      box(1.35, 0.3, 1, 0.2, 0.1, [150, 200, 0])
      box(0.42, 0.85, 0.62, 0.62, 0.31, [120, 0, 255])
      box(1.25, 0.92, 1.3, 0.17, 0.08, TEXT)
      box(1.25, 1.22, 0.85, 0.14, 0.07, MUTED)
      box(0.42, 1.85, w - 0.84, 1.75, 0.24, HERO)
      box(0.7, 2.15, 1, 0.15, 0.07, ON_HERO)
      box(0.7, 2.48, 1.7, 0.34, 0.08, ON_HERO)
      box(0.7, 3.12, 0.95, 0.2, 0.1, ON_HERO)
      for (let i = 0; i < 3; i++) {
        const y = 3.98 + i * 0.84
        box(0.42, y, 0.5, 0.5, 0.15, SOFT)
        box(1.12, y + 0.05, [1.35, 1.05, 1.5][i], 0.15, 0.07, TEXT)
        box(1.12, y + 0.31, [0.8, 1.2, 0.7][i], 0.12, 0.06, MUTED)
        box(2.9, y + 0.15, 0.38, 0.18, 0.09, i === 1 ? HOTSPOT : MUTED)
      }
      box(0.42, 6.55, w - 0.84, 0.52, 0.26, PANEL)
      for (let i = 0; i < 4; i++) {
        box(0.72 + i * 0.68, 6.7, 0.22, 0.22, 0.07, i ? SOFT : HOTSPOT)
      }
    },
  },
  chat: {
    frame: PHONE,
    paint(box, w) {
      box(1.35, 0.3, 1, 0.2, 0.1, [150, 200, 0])
      box(0.42, 0.82, 0.56, 0.56, 0.28, HOTSPOT)
      box(1.16, 0.88, 1.2, 0.17, 0.08, TEXT)
      box(1.16, 1.17, 0.7, 0.13, 0.06, MUTED)
      box(0.42, 1.8, 1.95, 0.72, 0.3, PANEL)
      box(0.66, 1.98, 1.4, 0.13, 0.06, TEXT)
      box(0.66, 2.22, 0.95, 0.13, 0.06, TEXT)
      box(w - 2.55, 2.76, 2.13, 0.98, 0.3, HERO)
      box(w - 2.3, 2.96, 1.6, 0.13, 0.06, ON_HERO)
      box(w - 2.3, 3.2, 1.3, 0.13, 0.06, ON_HERO)
      box(w - 2.3, 3.44, 0.8, 0.13, 0.06, ON_HERO)
      box(0.42, 3.98, 1.5, 0.5, 0.25, PANEL)
      box(0.66, 4.16, 0.9, 0.13, 0.06, TEXT)
      box(w - 1.95, 4.72, 1.53, 0.5, 0.25, HERO)
      box(w - 1.7, 4.9, 1, 0.13, 0.06, ON_HERO)
      box(0.42, 5.46, 0.95, 0.5, 0.25, PANEL)
      for (let i = 0; i < 3; i++) {
        box(0.62 + i * 0.22, 5.64, 0.13, 0.13, 0.065, TEXT)
      }
      box(0.42, 6.5, w - 1.55, 0.56, 0.28, PANEL)
      box(0.68, 6.71, 1.1, 0.13, 0.06, MUTED)
      box(w - 0.98, 6.5, 0.56, 0.56, 0.28, HOTSPOT)
    },
  },
  saas: {
    frame: WINDOW,
    paint(box, w, h) {
      chrome(box)
      box(0.25, 0.85, 1.6, h - 1.1, 0.16, PANEL)
      for (let i = 0; i < 5; i++) {
        box(0.45, 1.12 + i * 0.44, 0.2, 0.2, 0.06, i ? SOFT : HOTSPOT)
        box(
          0.78,
          1.16 + i * 0.44,
          [0.8, 0.6, 0.72, 0.5, 0.66][i],
          0.12,
          0.06,
          i ? MUTED : TEXT,
        )
      }
      for (let i = 0; i < 3; i++) {
        box(2.1 + i * 1.98, 0.85, 1.82, 1.05, 0.16, i === 0 ? HERO : PANEL)
        box(2.3 + i * 1.98, 1.06, 0.7, 0.12, 0.06, i === 0 ? ON_HERO : MUTED)
        box(2.3 + i * 1.98, 1.34, 1.05, 0.3, 0.08, i === 0 ? ON_HERO : TEXT)
      }
      box(2.1, 2.1, w - 2.35, h - 2.35, 0.16, PANEL)
      const bars = [0.6, 0.95, 0.8, 1.35, 1.1, 1.6, 1.4, 2, 1.75, 2.35]
      bars.forEach((height, i) =>
        box(
          2.42 + i * 0.56,
          h - 0.55 - height,
          0.34,
          height,
          0.08,
          i === 9 ? HOTSPOT : SOFT,
        ),
      )
    },
  },
  store: {
    frame: WINDOW,
    paint(box, w) {
      chrome(box)
      box(0.3, 0.88, 1.1, 0.2, 0.08, TEXT)
      box(w - 1.5, 0.86, 1.2, 0.26, 0.13, HOTSPOT)
      box(0.3, 1.3, w - 0.6, 1.3, 0.2, HERO)
      box(0.62, 1.58, 2.4, 0.26, 0.08, ON_HERO)
      box(0.62, 2, 1.5, 0.15, 0.07, ON_HERO)
      for (let i = 0; i < 4; i++) {
        const x = 0.3 + i * 1.94
        box(x, 2.82, 1.78, 1.55, 0.18, PANEL)
        box(x + 0.52, 3.16, 0.74, 0.86, 0.2, i === 1 ? HOTSPOT : SOFT)
        box(x, 4.55, 1.1, 0.15, 0.07, TEXT)
        box(x, 4.83, 0.65, 0.13, 0.06, MUTED)
      }
    },
  },
  assistant: {
    frame: WINDOW,
    paint(box, w, h) {
      chrome(box)
      box(w - 3.9, 1, 3.4, 0.62, 0.28, HERO)
      box(w - 3.62, 1.24, 2.7, 0.14, 0.07, ON_HERO)
      box(0.5, 1.95, 0.46, 0.46, 0.23, HOTSPOT)
      const lines = [5.4, 5.9, 4.6, 5.6, 3.1]
      lines.forEach((length, i) =>
        box(1.2, 2 + i * 0.3, length, 0.15, 0.07, i === 2 ? MUTED : TEXT),
      )
      box(1.2, 3.62, 1.9, 0.62, 0.16, PANEL)
      box(3.28, 3.62, 1.9, 0.62, 0.16, PANEL)
      box(1.42, 3.86, 1.1, 0.14, 0.07, SOFT)
      box(3.5, 3.86, 1.3, 0.14, 0.07, SOFT)
      box(0.5, h - 0.98, w - 1, 0.62, 0.31, PANEL)
      box(0.82, h - 0.74, 2.2, 0.14, 0.07, MUTED)
      box(w - 1.05, h - 0.9, 0.46, 0.46, 0.23, HOTSPOT)
    },
  },
  internal: {
    frame: WINDOW,
    paint(box, w) {
      chrome(box)
      box(0.3, 0.88, 1.5, 0.22, 0.08, TEXT)
      box(w - 1.7, 0.84, 1.4, 0.32, 0.1, HOTSPOT)
      box(0.3, 1.38, w - 0.6, 0.42, 0.1, SOFT)
      for (let row = 0; row < 7; row++) {
        const y = 1.98 + row * 0.49
        box(0.4, y, 0.22, 0.22, 0.06, row === 2 || row === 4 ? HOTSPOT : SOFT)
        box(0.9, y + 0.04, 0.9 + noise(row) * 0.8, 0.14, 0.07, TEXT)
        box(2.95, y + 0.04, 0.8 + noise(row + 9) * 0.9, 0.14, 0.07, MUTED)
        box(4.95, y + 0.04, 0.7 + noise(row + 20) * 0.6, 0.14, 0.07, MUTED)
        box(6.75, y, 0.95, 0.24, 0.12, row === 2 || row === 4 ? HERO : PANEL)
      }
    },
  },
}

function chrome(box: Paint) {
  for (let i = 0; i < 3; i++) {
    box(0.3 + i * 0.28, 0.32, 0.17, 0.17, 0.085, i ? SOFT : HOTSPOT)
  }
  box(2.2, 0.28, 3.8, 0.26, 0.13, PANEL)
}

/** Whatever you picked, assembling itself out of grains. */
export function deviceFormation(
  app: RewindAppId,
  { phone, lite }: FormationOptions,
): Formation {
  const { frame, paint } = SCREENS[app]
  const { width, height, radius } = frame
  const isPhone = frame === PHONE
  const pitch = (isPhone ? 0.043 : 0.052) * (lite ? 1.3 : 1)
  const columns = Math.round(width / pitch)
  const rows = Math.round(height / pitch)
  const zoom = 8
  const canvas = document.createElement('canvas')
  canvas.width = columns * zoom
  canvas.height = rows * zoom
  const context = canvas.getContext('2d', { willReadFrequently: true })
  const px = (value: number) => (value / pitch) * zoom
  const box: Paint = (x, y, w, h, r, [lift, white, pink]) => {
    if (!context) return
    context.fillStyle = `rgb(${lift},${white},${pink})`
    context.beginPath()
    context.roundRect(px(x), px(y), px(w), px(h), px(r))
    context.fill()
  }
  box(0, 0, width, height, radius, [150, 255, 0])
  box(0.13, 0.13, width - 0.26, height - 0.26, radius - 0.12, SCREEN)
  paint(box, width, height)
  const pixels = context?.getImageData(0, 0, canvas.width, canvas.height).data

  const grains = new Pieces(20_000)
  const dark = new Color('#3e3e4e')
  const white = new Color('#ffffff')
  const pink = new Color(PINK).multiplyScalar(1.7)
  const grow = pitch / 0.043
  let index = 0
  const place = (
    x: number,
    y: number,
    z: number,
    light: number,
    isPink: boolean,
    isEdge: boolean,
  ) => {
    index += 1
    // The top right is still arriving.
    const loose =
      Math.max(0, (x / width) * 0.75 + (1 - y / height) * 0.55 - 0.62) / 0.68
    const flies =
      noise(index * 1.7) < loose ** 1.25 * 0.95
        ? noise(index + 11) ** 1.6 * (0.35 + loose * 2.6)
        : 0
    const angle = noise(index + 5) * 0.9 - 0.1
    const size =
      (isEdge ? 0.8 : 0.35 + 0.65 * Math.max(light, isPink ? 1 : 0)) *
      (flies ? 0.55 + noise(index + 8) * 0.9 : 1) *
      grow
    grains.add(
      v(
        x - width / 2 + flies * Math.cos(angle) * 1.25,
        height / 2 - y + flies * Math.sin(angle) * 1.15,
        z + (noise(index + 3) - 0.35) * flies * 1.5,
      ),
      turn(
        noise(index + 1) * flies * 2,
        noise(index + 2) * flies * 2,
        (noise(index + 4) - 0.5) * flies * 2.5,
      ).multiply(turn(0, Math.PI / 2, 0)),
      v(0.026 * size, 0.029 * size, 0.0235 * size),
      Math.min(1, flies),
      {
        color: isPink ? pink : dark.clone().lerp(white, light),
        metal: 0.3,
        glow: isPink ? 0.2 : 0.06,
      },
    )
  }
  for (let row = 0; row < rows; row++) {
    for (let column = 0; column < columns; column++) {
      const at =
        (Math.floor((row + 0.5) * zoom) * canvas.width +
          Math.floor((column + 0.5) * zoom)) *
        4
      if (!pixels || pixels[at + 3] < 128) continue
      place(
        (column + 0.5 + (row % 2) * 0.5) * pitch,
        (row + 0.5) * pitch,
        (pixels[at] / 255) * 0.42,
        pixels[at + 1] / 255,
        pixels[at + 2] > 128,
        false,
      )
    }
  }
  // The body has thickness: its outline, repeated through the depth.
  const outline: [number, number][] = []
  const edge = 0.05 * (lite ? 1.4 : 1)
  const side = (x1: number, y1: number, x2: number, y2: number) => {
    const count = Math.round(Math.hypot(x2 - x1, y2 - y1) / edge)
    for (let i = 0; i < count; i++) {
      outline.push([x1 + ((x2 - x1) * i) / count, y1 + ((y2 - y1) * i) / count])
    }
  }
  const corner = (x: number, y: number, from: number) => {
    const count = Math.round((radius * Math.PI) / 2 / edge)
    for (let i = 0; i < count; i++) {
      const angle = from + ((i / count) * Math.PI) / 2
      outline.push([x + Math.cos(angle) * radius, y + Math.sin(angle) * radius])
    }
  }
  side(radius, 0, width - radius, 0)
  corner(width - radius, radius, -Math.PI / 2)
  side(width, radius, width, height - radius)
  corner(width - radius, height - radius, 0)
  side(width - radius, height, radius, height)
  corner(radius, height - radius, Math.PI / 2)
  side(0, height - radius, 0, radius)
  corner(radius, radius, Math.PI)
  const layers = isPhone ? 11 : 6
  for (let layer = 0; layer < layers; layer++) {
    for (const [x, y] of outline) {
      place(
        x,
        y,
        0.2 - layer * 0.062,
        layer === 0 ? 0.92 : 0.42,
        layer > layers - 3,
        true,
      )
    }
  }
  return {
    ...BASE,
    grains,
    light: [2.2, 60],
    flow: [0, 0, 1],
    push: [0, 0, 0.55, 0],
    reach: [0.8, 0.8, 1],
    rotation: isPhone ? [-0.08, -0.5, 0.06] : [-0.1, -0.42, 0.04],
    props: () => createBackGlow(9, 0.2, -1.5),
    view: phone
      ? view([0, 0, 17.2], [0, 0, 0], isPhone ? 29 : 36, [0, 0])
      : view([0, 0, 17.2], [0, 0, 0], 32, isPhone ? [262, 8] : [330, -8]),
  }
}

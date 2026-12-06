/**
 * The path of the welding arc over the word "Rust" in the hero of `/home3`,
 * worked out from the letters themselves. The hero draws the word in a
 * canvas; here its letters are thinned to their centre lines, the centre
 * lines are traced into the strokes the arc runs, one letter after another,
 * and every pixel of the word is given the moment it is welded: when the arc
 * passes the nearest point of its path, and a moment later the further it is
 * from it, as the pool spreads.
 *
 * Everything here works on plain arrays, so it runs and is tested without a
 * browser.
 */

/** A shape as pixels, row after row: 1 where the shape is, 0 elsewhere. */
export type Mask = {
  data: Uint8Array
  width: number
  height: number
}

/** A stroke of the arc: x, y pairs in the order it runs them, and the connected shape (most often a letter) it belongs to. */
export type Stroke = {
  points: number[]
  part: number
}

/** One run of the arc, from where it catches to where it lifts, with the moment it reaches each point. */
export type WeldPass = {
  /** x, y pairs, evenly spaced. */
  points: Float32Array
  /** Seconds from the start of the weld. */
  times: Float32Array
  part: number
  /** Whether it goes on from where the last one stopped, without the arc lifting. */
  joined: boolean
}

export type WeldPlan = {
  passes: WeldPass[]
  /** Seconds from the start of the weld until the arc lifts for the last time. */
  duration: number
}

/** Where the arc is at a moment of the weld, and whether it burns there. */
export type ArcPoint = { x: number; y: number; burning: boolean }

/** The eight neighbours of a pixel, clockwise from the one above it. */
const DX = [0, 1, 1, 1, 0, -1, -1, -1]
const DY = [-1, -1, 0, 1, 1, 1, 0, -1]

/** A stroke turns no sharper than this (the cosine of the turn) and goes on: past it, a line is a branch, run later. */
const MAX_TURN = -0.2
/** Pixels back along a stroke from which its heading is taken. */
const HEADING = 3
/** A branch that runs out within this many pixels is a spur thinning leaves in a corner, not a stroke the arc goes on into. */
const SPUR = 3

function lengthOf(points: ArrayLike<number>): number {
  let length = 0
  for (let index = 2; index < points.length; index += 2) {
    length += Math.hypot(
      points[index] - points[index - 2],
      points[index + 1] - points[index - 1],
    )
  }
  return length
}

/**
 * Thins a shape to lines one pixel wide along its middle (Zhang and Suen,
 * 1984), keeping each piece of it in one piece: a letter becomes the centre
 * lines of its strokes.
 */
export function thin({ data, width, height }: Mask): Mask {
  const out = Uint8Array.from(data, (value) => (value ? 1 : 0))
  const around = new Uint8Array(8)
  const doomed: number[] = []
  for (let changed = true; changed; ) {
    changed = false
    for (let step = 0; step < 2; step++) {
      for (let y = 0; y < height; y++) {
        for (let x = 0; x < width; x++) {
          if (!out[y * width + x]) continue
          let count = 0
          for (let k = 0; k < 8; k++) {
            const nx = x + DX[k]
            const ny = y + DY[k]
            around[k] =
              nx >= 0 && ny >= 0 && nx < width && ny < height
                ? out[ny * width + nx]
                : 0
            count += around[k]
          }
          if (count < 2 || count > 6) continue
          let rises = 0
          for (let k = 0; k < 8; k++) {
            if (!around[k] && around[(k + 1) % 8]) rises++
          }
          if (rises !== 1) continue
          const north = around[0]
          const east = around[2]
          const south = around[4]
          const west = around[6]
          const kept =
            step === 0
              ? north * east * south || east * south * west
              : north * east * west || north * south * west
          if (!kept) doomed.push(y * width + x)
        }
      }
      for (const index of doomed) out[index] = 0
      if (doomed.length) changed = true
      doomed.length = 0
    }
  }
  return { data: out, width, height }
}

/**
 * Traces the lines of a thinned shape into the strokes an arc would run:
 * shape by shape from left to right, each from its leftmost loose end, on
 * as straight as the line allows. Where a line branches, the branch is run
 * next, from the point nearest where the arc lifted. A branch shorter than
 * `minLength` pixels is left out: thinning leaves such spurs in the corners
 * of a letter.
 *
 * Points are pixel centres.
 */
export function traceStrokes(skeleton: Mask, minLength: number): Stroke[] {
  const { width, height } = skeleton
  const size = width * height
  /** 0 off the lines; 1 on a line still to be run; 2 run, or let go beside a line that was. */
  const state = Uint8Array.from(skeleton.data, (value) => (value ? 1 : 0))
  const xOf = (index: number) => index % width
  const yOf = (index: number) => Math.floor(index / width)
  const neighbour = (index: number, k: number) => {
    const x = xOf(index) + DX[k]
    const y = yOf(index) + DY[k]
    return x >= 0 && y >= 0 && x < width && y < height ? y * width + x : -1
  }

  // The connected shapes, from left to right.
  const owner = new Int32Array(size).fill(-1)
  const parts: { pixels: number[]; left: number; top: number }[] = []
  for (let seed = 0; seed < size; seed++) {
    if (!state[seed] || owner[seed] >= 0) continue
    const part = { pixels: [] as number[], left: xOf(seed), top: yOf(seed) }
    owner[seed] = parts.length
    const stack = [seed]
    while (stack.length) {
      const index = stack.pop() as number
      part.pixels.push(index)
      part.left = Math.min(part.left, xOf(index))
      for (let k = 0; k < 8; k++) {
        const next = neighbour(index, k)
        if (next >= 0 && state[next] && owner[next] < 0) {
          owner[next] = parts.length
          stack.push(next)
        }
      }
    }
    parts.push(part)
  }
  const order = parts
    .map((_, index) => index)
    .sort(
      (a, b) => parts[a].left - parts[b].left || parts[a].top - parts[b].top,
    )

  /** How many pixels a line runs on from `from`, up to `limit`, through pixels still to be run and not in `blocked`. */
  const reach = (from: number, blocked: Set<number>, limit: number) => {
    const seen = new Set([from])
    let frontier = [from]
    let depth = 0
    while (depth < limit) {
      const next: number[] = []
      for (const index of frontier) {
        for (let k = 0; k < 8; k++) {
          const pixel = neighbour(index, k)
          if (
            pixel >= 0 &&
            state[pixel] === 1 &&
            !seen.has(pixel) &&
            !blocked.has(pixel)
          ) {
            seen.add(pixel)
            next.push(pixel)
          }
        }
      }
      if (!next.length) break
      frontier = next
      depth++
    }
    return depth
  }

  /** Runs a line from `start` (and from `from` before it, where the stroke branches off one already run) for as long as it goes on. */
  const walk = (from: number, start: number) => {
    const path = from >= 0 ? [from, start] : [start]
    state[start] = 2
    let current = start
    for (;;) {
      const back = path[Math.max(0, path.length - 1 - HEADING)]
      const headingX = xOf(current) - xOf(back)
      const headingY = yOf(current) - yOf(back)
      const heading = Math.hypot(headingX, headingY)
      const options: { pixel: number; turn: number }[] = []
      for (let k = 0; k < 8; k++) {
        const pixel = neighbour(current, k)
        if (pixel < 0 || state[pixel] !== 1) continue
        const turn = heading
          ? (DX[k] * headingX + DY[k] * headingY) /
            (heading * Math.hypot(DX[k], DY[k]))
          : 0
        if (turn < MAX_TURN) continue
        options.push({ pixel, turn })
      }
      if (!options.length) break
      let choice = options[0]
      if (options.length > 1) {
        // A line that goes on is taken before a spur, then the straightest.
        const blocked = new Set([current])
        for (let k = 0; k < 8; k++) blocked.add(neighbour(current, k))
        let best = -Infinity
        for (const option of options) {
          blocked.delete(option.pixel)
          const long = reach(option.pixel, blocked, SPUR + 1) > SPUR
          blocked.add(option.pixel)
          const score = (long ? 2 : 0) + option.turn
          if (score > best) {
            best = score
            choice = option
          }
        }
      }
      state[choice.pixel] = 2
      path.push(choice.pixel)
      current = choice.pixel
    }
    return path
  }

  const strokes: Stroke[] = []
  for (const part of order) {
    const { pixels } = parts[part]
    /** Where the arc last lifted in this shape; -1 before it has run there. */
    let lifted = -1
    for (;;) {
      let from = -1
      let start = -1
      let best = Infinity
      // A branch off what has been run, nearest where the arc lifted.
      for (const index of pixels) {
        if (state[index] !== 1) continue
        let touching = -1
        for (let k = 0; k < 8 && touching < 0; k++) {
          const pixel = neighbour(index, k)
          if (pixel >= 0 && state[pixel] === 2) touching = pixel
        }
        if (touching < 0) continue
        const score =
          lifted < 0
            ? xOf(index) * height + yOf(index)
            : (xOf(index) - xOf(lifted)) ** 2 + (yOf(index) - yOf(lifted)) ** 2
        if (score < best) {
          best = score
          from = touching
          start = index
        }
      }
      // Or else a loose end of what is left: the leftmost, then the topmost.
      if (start < 0) {
        for (const index of pixels) {
          if (state[index] !== 1) continue
          let count = 0
          for (let k = 0; k < 8; k++) {
            const pixel = neighbour(index, k)
            if (pixel >= 0 && state[pixel] === 1) count++
          }
          const score =
            (count > 1 ? size : 0) + xOf(index) * height + yOf(index)
          if (score < best) {
            best = score
            start = index
          }
        }
      }
      if (start < 0) break

      const path = walk(from, start)
      // On a diagonal a thinned line is two pixels wide in places: what is
      // beside the stroke goes with it.
      for (const index of path) {
        for (let k = 0; k < 8; k++) {
          const pixel = neighbour(index, k)
          if (pixel >= 0 && state[pixel] === 1) state[pixel] = 2
        }
      }
      const points = path.flatMap((index) => [
        xOf(index) + 0.5,
        yOf(index) + 0.5,
      ])
      if (lengthOf(points) >= minLength) {
        strokes.push({ points, part })
        lifted = path[path.length - 1]
      }
    }
  }
  return strokes
}

/** Smooths the pixel steps out of a stroke, with an average over `radius` points either side, keeping its ends where they are. */
export function smoothStroke(points: number[], radius: number): number[] {
  const count = points.length / 2
  const out = points.slice()
  for (let index = 1; index < count - 1; index++) {
    const span = Math.min(radius, index, count - 1 - index)
    let x = 0
    let y = 0
    for (let offset = -span; offset <= span; offset++) {
      x += points[(index + offset) * 2]
      y += points[(index + offset) * 2 + 1]
    }
    out[index * 2] = x / (span * 2 + 1)
    out[index * 2 + 1] = y / (span * 2 + 1)
  }
  return out
}

/** Points every `step` along a line, from its first point to its last. */
function resample(points: number[], step: number): Float32Array {
  const out = [points[0], points[1]]
  /** How far the line has gone since the last point out. */
  let carried = 0
  for (let index = 2; index < points.length; index += 2) {
    const fromX = points[index - 2]
    const fromY = points[index - 1]
    const length = Math.hypot(points[index] - fromX, points[index + 1] - fromY)
    let along = step - carried
    for (; along <= length; along += step) {
      const amount = along / length
      out.push(
        fromX + (points[index] - fromX) * amount,
        fromY + (points[index + 1] - fromY) * amount,
      )
    }
    carried = length - (along - step)
  }
  const lastX = points[points.length - 2]
  const lastY = points[points.length - 1]
  if (out[out.length - 2] !== lastX || out[out.length - 1] !== lastY) {
    out.push(lastX, lastY)
  }
  return Float32Array.from(out)
}

/**
 * When the arc reaches each point of each stroke. It runs every stroke at
 * one steady pace, so that the strokes take `duration` seconds in all, and
 * lifts between two of them for `gap` seconds within a shape and `partGap`
 * between two shapes, unless the next stroke starts where the last one
 * stopped. Points are resampled every `step`.
 */
export function planWeld(
  strokes: Stroke[],
  {
    duration,
    gap,
    partGap,
    step,
  }: { duration: number; gap: number; partGap: number; step: number },
): WeldPlan {
  const total = strokes.reduce(
    (sum, stroke) => sum + lengthOf(stroke.points),
    0,
  )
  if (!(total > 0) || !(duration > 0)) return { passes: [], duration: 0 }
  const speed = total / duration
  const passes: WeldPass[] = []
  let time = 0
  for (const stroke of strokes) {
    const points = resample(stroke.points, step)
    const previous = passes[passes.length - 1]
    let joined = false
    if (previous) {
      const end = previous.points.length
      const distance = Math.hypot(
        points[0] - previous.points[end - 2],
        points[1] - previous.points[end - 1],
      )
      joined = distance <= step * 3
      time += joined
        ? distance / speed
        : stroke.part === previous.part
          ? gap
          : partGap
    }
    const times = new Float32Array(points.length / 2)
    times[0] = time
    for (let index = 1; index < times.length; index++) {
      time +=
        Math.hypot(
          points[index * 2] - points[index * 2 - 2],
          points[index * 2 + 1] - points[index * 2 - 1],
        ) / speed
      times[index] = time
    }
    passes.push({ points, times, part: stroke.part, joined })
  }
  return { passes, duration: time }
}

/** Where the arc is, `time` seconds into the weld. While it is lifted it waits at the start of its next stroke. */
export function arcAt({ passes }: WeldPlan, time: number): ArcPoint {
  for (const pass of passes) {
    const { points, times } = pass
    const last = times.length - 1
    if (time < times[0]) {
      return { x: points[0], y: points[1], burning: pass.joined }
    }
    if (time > times[last]) continue
    let low = 0
    let high = last
    while (high - low > 1) {
      const middle = (low + high) >> 1
      if (times[middle] <= time) low = middle
      else high = middle
    }
    const span = times[high] - times[low]
    const amount = span > 0 ? (time - times[low]) / span : 0
    return {
      x: points[low * 2] + (points[high * 2] - points[low * 2]) * amount,
      y:
        points[low * 2 + 1] +
        (points[high * 2 + 1] - points[low * 2 + 1]) * amount,
      burning: true,
    }
  }
  const pass = passes[passes.length - 1]
  if (!pass) return { x: 0, y: 0, burning: false }
  const end = pass.points.length
  return { x: pass.points[end - 2], y: pass.points[end - 1], burning: false }
}

/**
 * The moment each pixel of a word is welded: as the arc passes the point of
 * its path nearest to it (nearest through the letter, not across the gap to
 * another), and later the further it is from that point, the pool spreading
 * `spread` units a second. A pixel the path never comes near is welded as
 * the arc lifts for the last time; one off the letters (`coverage` 0) never
 * is.
 *
 * The path is in the units of `plan`. It is moved by `offsetX`, `offsetY`,
 * then scaled by `scale` onto the pixels.
 */
export function stampWeldTimes(
  coverage: ArrayLike<number>,
  width: number,
  height: number,
  plan: WeldPlan,
  {
    scale,
    offsetX,
    offsetY,
    spread,
  }: { scale: number; offsetX: number; offsetY: number; spread: number },
): Float32Array {
  const size = width * height
  const time = new Float32Array(size).fill(Infinity)
  const distance = new Float32Array(size).fill(Infinity)
  for (const { points, times } of plan.passes) {
    for (let index = 0; index < times.length; index++) {
      const x = Math.floor((points[index * 2] + offsetX) * scale)
      const y = Math.floor((points[index * 2 + 1] + offsetY) * scale)
      if (x < 0 || y < 0 || x >= width || y >= height) continue
      const pixel = y * width + x
      distance[pixel] = 0
      time[pixel] = Math.min(time[pixel], times[index])
    }
  }

  // Each pixel takes the time of its nearest point of the path, the distance
  // carried across the letter in passes one way and back until it settles.
  const axial = 1 / scale
  const diagonal = Math.SQRT2 / scale
  let changed = false
  const relax = (pixel: number, from: number, step: number) => {
    const through = distance[from] + step
    if (through < distance[pixel] - 1e-6) {
      distance[pixel] = through
      time[pixel] = time[from]
      changed = true
    }
  }
  for (let round = 0; round < 32; round++) {
    changed = false
    for (let y = 0; y < height; y++) {
      for (let x = 0; x < width; x++) {
        const pixel = y * width + x
        if (!coverage[pixel] || distance[pixel] === 0) continue
        if (x > 0) relax(pixel, pixel - 1, axial)
        if (y > 0) {
          relax(pixel, pixel - width, axial)
          if (x > 0) relax(pixel, pixel - width - 1, diagonal)
          if (x < width - 1) relax(pixel, pixel - width + 1, diagonal)
        }
      }
    }
    for (let y = height - 1; y >= 0; y--) {
      for (let x = width - 1; x >= 0; x--) {
        const pixel = y * width + x
        if (!coverage[pixel] || distance[pixel] === 0) continue
        if (x < width - 1) relax(pixel, pixel + 1, axial)
        if (y < height - 1) {
          relax(pixel, pixel + width, axial)
          if (x < width - 1) relax(pixel, pixel + width + 1, diagonal)
          if (x > 0) relax(pixel, pixel + width - 1, diagonal)
        }
      }
    }
    if (!changed) break
  }

  for (let pixel = 0; pixel < size; pixel++) {
    if (!coverage[pixel]) time[pixel] = Infinity
    else if (distance[pixel] === Infinity) time[pixel] = plan.duration
    else time[pixel] += distance[pixel] / spread
  }
  return time
}

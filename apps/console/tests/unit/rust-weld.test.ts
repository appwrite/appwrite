import { describe, expect, test } from 'bun:test'
import {
  arcAt,
  planWeld,
  stampWeldTimes,
  thin,
  traceStrokes,
  type Mask,
  type Stroke,
} from '@/lib/marketing/rust-weld'

/** A mask from rows of text: '#' is in the shape. */
function maskOf(rows: string[]): Mask {
  const width = rows[0].length
  const data = new Uint8Array(width * rows.length)
  rows.forEach((row, y) => {
    for (let x = 0; x < width; x++) data[y * width + x] = row[x] === '#' ? 1 : 0
  })
  return { data, width, height: rows.length }
}

/** A mask of filled rectangles, given as [left, top, width, height]. */
function boxes(width: number, height: number, rects: number[][]): Mask {
  const data = new Uint8Array(width * height)
  for (const [left, top, w, h] of rects) {
    for (let y = top; y < top + h; y++) {
      for (let x = left; x < left + w; x++) data[y * width + x] = 1
    }
  }
  return { data, width, height }
}

function pixels({ data, width }: Mask): [number, number][] {
  const out: [number, number][] = []
  data.forEach((value, index) => {
    if (value) out.push([index % width, Math.floor(index / width)])
  })
  return out
}

function neighbours(mask: Mask, x: number, y: number): number {
  let count = 0
  for (let dy = -1; dy <= 1; dy++) {
    for (let dx = -1; dx <= 1; dx++) {
      if (!dx && !dy) continue
      const nx = x + dx
      const ny = y + dy
      if (nx < 0 || ny < 0 || nx >= mask.width || ny >= mask.height) continue
      count += mask.data[ny * mask.width + nx]
    }
  }
  return count
}

/** How many 8-connected pieces a mask is in. */
function pieces(mask: Mask): number {
  const seen = new Uint8Array(mask.data.length)
  let count = 0
  for (const [x, y] of pixels(mask)) {
    if (seen[y * mask.width + x]) continue
    count++
    const stack = [[x, y]]
    seen[y * mask.width + x] = 1
    while (stack.length) {
      const [cx, cy] = stack.pop() as number[]
      for (let dy = -1; dy <= 1; dy++) {
        for (let dx = -1; dx <= 1; dx++) {
          const nx = cx + dx
          const ny = cy + dy
          if (nx < 0 || ny < 0 || nx >= mask.width || ny >= mask.height) {
            continue
          }
          const index = ny * mask.width + nx
          if (mask.data[index] && !seen[index]) {
            seen[index] = 1
            stack.push([nx, ny])
          }
        }
      }
    }
  }
  return count
}

function pointsOf(stroke: Stroke): [number, number][] {
  const out: [number, number][] = []
  for (let index = 0; index < stroke.points.length; index += 2) {
    out.push([stroke.points[index], stroke.points[index + 1]])
  }
  return out
}

describe('thin', () => {
  test('thins a bar to one line along its middle', () => {
    const bar = boxes(26, 13, [[3, 3, 20, 7]])

    const line = thin(bar)

    expect(pieces(line)).toBe(1)
    for (let x = 7; x <= 18; x++) {
      const column = pixels(line).filter(([px]) => px === x)
      expect(column).toHaveLength(1)
      expect(Math.abs(column[0][1] - 6)).toBeLessThanOrEqual(1)
    }
  })

  test('keeps a ring a closed loop', () => {
    const ring = maskOf([
      '..............',
      '...########...',
      '..##########..',
      '.####....####.',
      '.###......###.',
      '.###......###.',
      '.###......###.',
      '.####....####.',
      '..##########..',
      '...########...',
      '..............',
    ])

    const loop = thin(ring)

    expect(pieces(loop)).toBe(1)
    for (const [x, y] of pixels(loop)) {
      expect(neighbours(loop, x, y)).toBeGreaterThanOrEqual(2)
    }
  })
})

describe('traceStrokes', () => {
  // A "T": a bar across the top and a stem down from its middle.
  const tee = thin(
    boxes(36, 34, [
      [3, 3, 30, 5],
      [16, 3, 5, 28],
    ]),
  )

  test('runs every line of a shape, from its leftmost loose end', () => {
    const strokes = traceStrokes(tee, 4)

    expect(strokes.length).toBeGreaterThanOrEqual(2)
    const [startX] = pointsOf(strokes[0])[0]
    const leftmost = Math.min(...pixels(tee).map(([x]) => x)) + 0.5
    expect(startX).toBe(leftmost)
    // Every pixel of the lines is on a stroke or right beside one.
    const run = strokes.flatMap(pointsOf)
    for (const [x, y] of pixels(tee)) {
      const near = run.some(
        ([px, py]) =>
          Math.abs(px - (x + 0.5)) <= 1 && Math.abs(py - (y + 0.5)) <= 1,
      )
      expect(near).toBe(true)
    }
  })

  test('goes straight on across a junction before taking the branch', () => {
    const [across, ...rest] = traceStrokes(tee, 4)

    const points = pointsOf(across)
    const [endX] = points[points.length - 1]
    expect(endX).toBeGreaterThan(26)
    expect(Math.max(...points.map(([, y]) => y))).toBeLessThan(9)
    // The stem is run next, from the junction.
    const stem = pointsOf(rest[0])
    expect(Math.abs(stem[0][0] - 18.5)).toBeLessThanOrEqual(2)
    expect(stem[stem.length - 1][1]).toBeGreaterThan(25)
  })

  test('leaves out spurs shorter than the given length', () => {
    const spurred = maskOf([
      '....................',
      '..........#.........',
      '.........#..........',
      '.##################.',
      '....................',
    ])

    const strokes = traceStrokes(spurred, 4)

    expect(strokes).toHaveLength(1)
    expect(pointsOf(strokes[0]).length).toBeGreaterThanOrEqual(18)
  })

  test('runs the shapes from left to right', () => {
    const two = thin(
      boxes(60, 20, [
        [36, 4, 18, 5],
        [4, 4, 18, 5],
      ]),
    )

    const strokes = traceStrokes(two, 4)

    expect(strokes).toHaveLength(2)
    expect(strokes[0].part).not.toBe(strokes[1].part)
    expect(pointsOf(strokes[0])[0][0]).toBeLessThan(30)
    expect(pointsOf(strokes[1])[0][0]).toBeGreaterThan(30)
  })
})

describe('planWeld and arcAt', () => {
  const strokes: Stroke[] = [
    { points: [0, 0, 10, 0], part: 0 },
    { points: [20, 0, 20, 10], part: 1 },
    { points: [20, 10, 30, 10], part: 1 },
  ]
  const plan = planWeld(strokes, {
    duration: 3,
    gap: 0.05,
    partGap: 0.1,
    step: 0.5,
  })

  test('runs the strokes at one pace and lifts between shapes', () => {
    expect(plan.passes).toHaveLength(3)
    const [first, second, third] = plan.passes
    expect(first.times[first.times.length - 1]).toBeCloseTo(1, 5)
    expect(second.times[0]).toBeCloseTo(1.1, 5)
    expect(second.joined).toBe(false)
    // The third starts where the second stopped: the arc goes on.
    expect(third.joined).toBe(true)
    expect(third.times[0]).toBeCloseTo(2.1, 5)
    expect(plan.duration).toBeCloseTo(3.1, 5)
    for (const { times } of plan.passes) {
      for (let index = 1; index < times.length; index++) {
        expect(times[index]).toBeGreaterThan(times[index - 1])
      }
    }
  })

  test('says where the arc is and whether it burns', () => {
    expect(arcAt(plan, -0.2)).toEqual({ x: 0, y: 0, burning: false })
    const middle = arcAt(plan, 0.5)
    expect(middle.x).toBeCloseTo(5, 5)
    expect(middle.burning).toBe(true)
    // Lifted between the two shapes, it waits at the next start.
    expect(arcAt(plan, 1.05)).toEqual({ x: 20, y: 0, burning: false })
    expect(arcAt(plan, 9)).toEqual({ x: 30, y: 10, burning: false })
  })

  test('plans nothing for nothing', () => {
    expect(
      planWeld([], { duration: 2, gap: 0.05, partGap: 0.1, step: 0.5 }),
    ).toEqual({ passes: [], duration: 0 })
  })
})

describe('stampWeldTimes', () => {
  // A strip three pixels high, an isolated pixel under it, and a path along
  // its middle row over one second.
  const width = 12
  const height = 5
  const coverage = new Uint8Array(width * height)
  for (let y = 0; y < 3; y++) {
    for (let x = 0; x < width; x++) coverage[y * width + x] = 255
  }
  coverage[4 * width + 5] = 255
  const plan = planWeld([{ points: [0.5, 1.5, 11.5, 1.5], part: 0 }], {
    duration: 1,
    gap: 0,
    partGap: 0,
    step: 0.5,
  })
  const times = stampWeldTimes(coverage, width, height, plan, {
    scale: 1,
    offsetX: 0,
    offsetY: 0,
    spread: 10,
  })

  test('welds each pixel as the arc passes it, the edges a moment later', () => {
    for (let x = 1; x < width; x++) {
      expect(times[width + x]).toBeGreaterThan(times[width + x - 1])
    }
    // The path enters the pixel at x = 6, (6 - 0.5) / 11 of the way along.
    expect(times[width + 6]).toBeCloseTo(0.5, 2)
    // One pixel off the path, a tenth of a second later.
    expect(times[6] - times[width + 6]).toBeCloseTo(0.1, 2)
    expect(times[2 * width + 6] - times[width + 6]).toBeCloseTo(0.1, 2)
  })

  test('never welds a pixel off the letters, and welds a stray one last', () => {
    expect(times[3 * width + 5]).toBe(Infinity)
    expect(times[4 * width + 5]).toBeCloseTo(plan.duration, 5)
  })
})

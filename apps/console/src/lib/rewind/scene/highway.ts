import { CatmullRomCurve3, Color, Group } from 'three'
import { SCENE, view } from './base'
import type { Formation, FormationOptions, FormationProps } from './formation'
import { noise, Pieces, PINK } from './pieces'
import { disposeTree } from './props'
import {
  clamp,
  course,
  easeOut,
  Lights,
  mix,
  smooth,
  softGlow,
  stroke,
  vec,
  type Course,
} from './strokes'

export interface HighwayRow {
  id: string
  percent: number
}

type Spot = [x: number, z: number]
/** Where the roads bend and where they end, by how many there are. */
const FANS: Record<number, [mid: Spot, end: Spot][]> = {
  1: [
    [
      [-0.9, -4.6],
      [1.6, -12],
    ],
  ],
  2: [
    [
      [-3, -4.6],
      [-4.6, -11],
    ],
    [
      [3, -4.2],
      [5.4, -10],
    ],
  ],
  3: [
    [
      [-4.3, -4.6],
      [-6, -11],
    ],
    [
      [0.7, -4.6],
      [1.9, -11],
    ],
    [
      [4.9, -2.9],
      [8.2, -6.4],
    ],
  ],
  4: [
    [
      [-4.8, -4.6],
      [-6.6, -11],
    ],
    [
      [0.3, -4.6],
      [1.2, -11],
    ],
    [
      [3.9, -4],
      [6.4, -9],
    ],
    [
      [6, -1.2],
      [9.3, -3.6],
    ],
  ],
}

const lanesFor = (percent: number) =>
  percent >= 50
    ? 5
    : percent >= 30
      ? 4
      : percent >= 16
        ? 3
        : percent >= 8
          ? 2
          : 1

/** Everything fades towards the viewer, where the controls are. */
const fadeIn = (z: number) => 1 - smooth(2.4, 5.6, z)

interface Car {
  road: Course
  /** Where it is among the cars of its lane, 0 to 1. */
  slot: number
  distance: number
  half: number
  /** Trips along the road per second. */
  pace: number
  isLead: boolean
}

/** Traffic as a road for each product, with one car for every percent. */
export function highwayFormation(
  rows: HighwayRow[],
  { phone, tall: height }: FormationOptions,
): Formation {
  const count = Math.min(4, rows.length)
  const grains = new Pieces(9000)
  const anchors: Formation['anchors'] = {}
  const cars: Car[] = []
  const white = new Color('#ffffff')
  const divider = new Color('#a5a5b5')

  const widths = rows.map((row) => 0.1 + 0.48 * lanesFor(row.percent))
  const gap = 0.24
  const whole = widths.reduce((sum, width) => sum + width, gap * (count - 1))
  let edge = (count === 1 ? 0 : -0.4) - whole / 2

  rows.slice(0, 4).forEach((row, index) => {
    const lanes = lanesFor(row.percent)
    const width = widths[index]
    const start = edge + width / 2
    edge += width + gap
    const [mid, end] = FANS[count][index].map(([x, z]) =>
      phone ? vec(x * 0.62 + 0.1, 0, z * 1.12) : vec(x, 0, z),
    )
    const road = course(
      new CatmullRomCurve3(
        [vec(start, 0, 10), vec(start, 0, 5.5), vec(start, 0, 1.5), mid, end],
        false,
        'centripetal',
      ),
    )
    const steps = Math.round(road.length / 0.13)
    const rail = (distance: number) =>
      Array.from({ length: steps + 1 }, (_, i) =>
        road.beside(i / steps, distance),
      )
    const paint = (color: Color, glow: number) => (t: number) => {
      const near = fadeIn(road.at(t).z)
      return near < 0.02
        ? null
        : {
            color: color.clone().multiplyScalar(near),
            metal: 0,
            glow: glow * near,
          }
    }
    for (const side of [-1, 1]) {
      stroke(grains, rail((side * width) / 2), 0.03, paint(white, 0.35))
    }
    for (let lane = 1; lane < lanes; lane++) {
      const dash = paint(divider, 0.12)
      stroke(grains, rail(-width / 2 + (width * lane) / lanes), 0.02, (t, i) =>
        Math.floor(i / 3) % 2 ? null : dash(t),
      )
    }

    for (let i = 0; i < Math.max(1, row.percent); i++) {
      const lane = i % lanes
      const inLane = Math.ceil((row.percent - lane) / lanes)
      cars.push({
        road,
        slot:
          (Math.floor(i / lanes) + 0.2 + noise(i * 3.7 + index) * 0.6) /
            Math.max(1, inLane) +
          noise(lane * 9.1 + index * 3.3),
        distance: -width / 2 + (width * (lane + 0.5)) / lanes,
        half: (width / lanes) * 0.22,
        // Cars in a lane keep their distance; lanes overtake each other.
        pace: (1.5 + noise(lane * 2.3 + index * 5.1) * 0.7) / road.length,
        isLead: index === 0,
      })
    }
    anchors[row.id] = end.clone().add(vec(0, 0.35, 0))
  })

  const rest = phone
    ? view([0.2, 9.2 + (height - 1) * 11, 13.4], [0.2, 0, -2.6], 40, [0, 0])
    : view([0.4, 7.6, 12.2], [0.7, 0, -2], 38, [30, 118])

  return {
    ...SCENE,
    isCropped: true,
    isWide: true,
    grains,
    light: [1.2, 0],
    view: rest,
    // Up from behind the cars until every road is in sight.
    drive: (age) => {
      const up = smooth(0.7, 4.2, age)
      return {
        camera: [
          mix(-0.3, rest.camera[0], up),
          mix(3.4, rest.camera[1], up),
          mix(10.6, rest.camera[2], up),
        ],
        look: [
          mix(-0.3, rest.look[0], up),
          rest.look[1],
          mix(-3.4, rest.look[2], up),
        ],
      }
    },
    props: createCars,
    anchors,
  }

  function createCars(): FormationProps {
    const object = new Group()
    const lights = new Lights(cars.length * 2)
    const far = softGlow(PINK, phone ? 7 : 10)
    far.position.copy(anchors[rows[0].id]).add(vec(0, -0.3, -1))
    object.add(far, lights.mesh)
    const pink = new Color(PINK)
    const pale = new Color('#e9e9f2')
    let progress = 0
    return {
      object,
      isMoving: () => true,
      reveal: () => progress,
      update(shown, _time, age) {
        progress = smooth(0.2, 2, age)
        far.material.opacity = shown * 0.34 * smooth(0.6, 2, age)
        // They pour in from behind the viewer, then settle into cruising.
        const rush = age + 1.5 * (1 - Math.exp(-age * 1.1))
        cars.forEach((car, index) => {
          const lap = car.slot + rush * car.pace
          const at = lap - Math.floor(lap)
          const head = car.road.beside(at, car.distance)
          const tail = car.road.beside(
            Math.max(0, at - 0.95 / car.road.length),
            car.distance,
          )
          const light =
            shown *
            smooth(at * 1.1, at * 1.1 + 0.3, age) *
            fadeIn(head.z) *
            (1 - smooth(0.95, 1, at))
          const across = car.road
            .beside(at, car.distance + 1)
            .sub(head)
            .multiplyScalar(car.half)
          ;[-1, 1].forEach((side, k) => {
            const shift = across.clone().multiplyScalar(side).setY(0.12)
            lights.set(
              index * 2 + k,
              tail.clone().add(shift),
              head.clone().add(shift),
              0.04,
              car.isLead ? pink : pale,
              [0, light * (car.isLead ? 1 : 0.92)],
            )
          })
        })
        lights.commit()
      },
      dispose: () => disposeTree(object),
    }
  }
}

/** The number on a road while its cars are still coming in. */
export const countUp = (value: number, progress: number) =>
  Math.round(value * easeOut(clamp(progress * 1.25)))

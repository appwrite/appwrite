import { CatmullRomCurve3, Color, Group, type Vector3 } from 'three'
import { DAY_MS } from '../dates'
import { SCENE, view } from './base'
import type {
  Formation,
  FormationOptions,
  FormationProps,
  FormationView,
} from './formation'
import { noise, Pieces, PINK } from './pieces'
import { disposeTree } from './props'
import {
  along,
  course,
  dot,
  easeInOut,
  Lights,
  mix,
  smooth,
  softGlow,
  stroke,
  vec,
} from './strokes'

export interface Release {
  name: string
  at: Date
}

/** Public launches worth a sign, the most telling ones first. */
const RELEASES: Release[] = [
  { name: 'Appwrite 2.0', at: new Date(2026, 8, 7) },
  { name: 'Sites', at: new Date(2025, 4, 19) },
  { name: 'Messaging', at: new Date(2024, 1, 26) },
  { name: 'Appwrite 1.4', at: new Date(2023, 7, 30) },
  { name: 'TablesDB', at: new Date(2025, 7, 26) },
  { name: 'Appwrite Skills', at: new Date(2026, 2, 9) },
]

/** Where a day sits on the road: 0 when someone joined, 1 today. */
const placeOf = (at: Date, joined: Date, today: Date) =>
  (at.getTime() - joined.getTime()) /
  Math.max(DAY_MS, today.getTime() - joined.getTime())

/** What shipped while they were around, the most telling first. */
export function releasesSince(joined: Date, today: Date) {
  return RELEASES.map((release) => ({
    ...release,
    place: placeOf(release.at, joined, today),
  })).filter(({ place }) => place > 0.12 && place < 0.975)
}

const ROAD = new CatmullRomCurve3(
  [
    vec(3.4, 0, -46),
    vec(7.5, 0, -33),
    vec(1.5, 0, -20),
    vec(6.8, 0, -10.5),
    vec(1.4, 0, -3.6),
    vec(2.6, 0, 2.2),
    vec(5.4, 0, 7.4),
  ],
  false,
  'centripetal',
)
const WIDTH = 1.75

/** What a place next to another sign costs, which is more than any other flaw. */
const TAKEN = 1000

/** The drive from the first day to today. */
const START = 1.7
const DRIVE = 4

interface Spot {
  x: number
  y: number
}

/** Where a point lands once the camera has come to rest, in design pixels. */
function project(view: FormationView, at: Vector3, phone: boolean): Spot {
  const eye = vec(...view.camera)
  const ahead = vec(...view.look)
    .sub(eye)
    .normalize()
  const right = ahead
    .clone()
    .cross(vec(0, 1, 0))
    .normalize()
  const up = right.clone().cross(ahead)
  const way = at.clone().sub(eye)
  const scale =
    (phone ? 210 : 422) /
    Math.tan((view.fov * Math.PI) / 360) /
    Math.max(0.1, way.dot(ahead))
  return { x: way.dot(right) * scale, y: -way.dot(up) * scale }
}

/** Whether two spots are closer than this many halves of a sign. */
const isWithin = (a: Spot, b: Spot, halves: number) =>
  Math.abs(a.x - b.x) < 60 * halves && Math.abs(a.y - b.y) < 31 * halves

/** The time since someone joined as a road, with a post for every month. */
export function roadFormation(
  joined: Date,
  today: Date,
  { phone, tall: height, lite }: FormationOptions,
): Formation {
  const road = course(ROAD, 900)
  const pink = new Color(PINK)
  const white = new Color('#ffffff')
  const grains = new Pieces(12_000)
  const rest = phone
    ? view(
        [2.4, 7.4 + (height - 1) * (height > 1 ? 24 : 9), 16.5],
        [3.6, 0.4, -8],
        42,
        [0, 0],
      )
    : view([0.6, 5.4, 14.5], [2, 0.5, -8], 40, [110, 40])

  const anchors: Formation['anchors'] = {
    joined: road.at(0).add(vec(phone ? 0 : -1.8, phone ? 1.4 : 0.4, 0)),
  }

  const edge = (distance: number, steps: number) =>
    Array.from({ length: steps + 1 }, (_, i) =>
      road.beside(i / steps, distance),
    )
  for (const side of [-1, 1]) {
    stroke(grains, edge((side * WIDTH) / 2, 900), 0.034, (t) => ({
      color: pink.clone().lerp(white, smooth(0, 0.14, t)),
      metal: 0,
      glow: 0.6,
    }))
  }
  stroke(grains, edge(0, 900), 0.026, (t, i) =>
    Math.floor(i / 7) % 2
      ? null
      : {
          color: pink.clone().lerp(new Color('#a9a9ba'), smooth(0, 0.14, t)),
          metal: 0,
          glow: 0.25,
        },
  )

  // One pair of posts for every month.
  const months: number[] = []
  for (let month = 0; ; month++) {
    const place = placeOf(
      new Date(joined.getFullYear(), joined.getMonth() + month, 1),
      joined,
      today,
    )
    if (place > 1) break
    if (place >= 0) months.push(place)
  }
  const steel = { color: new Color('#8c8c9c'), metal: 0.5, glow: 0.08 }
  const upright = along(vec(0, 1, 0))
  for (const place of months) {
    for (const side of [-1, 1]) {
      const foot = road.beside(place, side * (WIDTH / 2 + 0.28))
      grains.add(
        foot.clone().add(vec(0, 0.16, 0)),
        upright,
        vec(0.026, 0.026, 0.16),
        0,
        steel,
      )
      dot(grains, foot.add(vec(0, 0.33, 0)), 0.05, white, 0.9)
    }
  }

  const start = project(rest, road.at(0), phone)
  // The first month is written above the start on phones, and beside it elsewhere.
  const taken: (Spot & { halves: number })[] = [
    { ...start, halves: 1.3 },
    phone
      ? { x: start.x, y: start.y - 34, halves: 1.7 }
      : { x: start.x - 90, y: start.y, halves: 1.7 },
  ]
  let room = phone ? 2 : 3
  for (const sign of releasesSince(joined, today)) {
    if (!room) break
    // Beside the road, where it hides neither the road nor another sign.
    const places = [-1, 1].flatMap((side) =>
      [0.75, 1.5, 2.3, 3.2].flatMap((away) =>
        [1.25, 1.9, 2.6, 3.3].map((tall) => {
          const foot = road.beside(sign.place, side * (WIDTH / 2 + away))
          const top = project(rest, foot.clone().add(vec(0, tall, 0)), phone)
          const spot = { x: top.x, y: top.y - 22 }
          const edge = Math.abs(spot.x + rest.offset[0])
          let cost = away * 0.6 + tall + (edge > (phone ? 145 : 640) ? 50 : 0)
          for (let i = 0; i <= 160; i++) {
            if (isWithin(spot, project(rest, road.at(i / 160), phone), 1))
              cost++
          }
          for (const other of taken) {
            if (isWithin(spot, other, other.halves)) cost += TAKEN
          }
          // The pole may not run through the first month either.
          for (const part of [0, 0.25, 0.5, 0.75]) {
            const at = foot.clone().add(vec(0, tall * part, 0))
            if (isWithin(project(rest, at, phone), taken[1], 0.8)) cost += TAKEN
          }
          return { foot, spot, tall, cost }
        }),
      ),
    )
    const { foot, spot, tall, cost } = places.reduce((best, place) =>
      place.cost < best.cost ? place : best,
    )
    // Rather no sign than one on top of something else.
    if (cost >= TAKEN) continue
    room--
    taken.push({ ...spot, halves: 2 })
    grains.add(
      foot.clone().add(vec(0, tall / 2, 0)),
      upright,
      vec(0.045, 0.045, tall / 2),
      0,
      { color: new Color('#c9c9d6'), metal: 0.6, glow: 0.12 },
    )
    anchors[sign.name] = foot.add(vec(0, tall, 0))
  }

  const dust = { color: new Color('#5c5c6c'), glow: 0.25 }
  for (let i = 0; i < (lite ? 4500 : 7000); i++) {
    dot(
      grains,
      vec((noise(i * 1.1) - 0.5) * 90, 0, 8 - noise(i * 2.7 + 0.3) * 62),
      0.018,
      dust.color,
      dust.glow,
    )
  }

  const travelled = (age: number) => easeInOut((age - START) / DRIVE)

  return {
    ...SCENE,
    isCropped: true,
    isWide: true,
    grains,
    light: [1.5, 0],
    view: rest,
    // Back to the first day, then along the road to today.
    drive: (age) => {
      const u = travelled(age)
      const home = smooth(0.45, 1, u)
      const { x, z } = road.at(u)
      const bend = mix(4.2, x, 0.55)
      return {
        camera: [
          mix(bend - 0.6, rest.camera[0], home),
          mix(2.5, rest.camera[1], smooth(0, 1, u)),
          z + mix(8.4, rest.camera[2] - 7.4, u),
        ],
        look: [
          mix(bend, rest.look[0], home),
          rest.look[1],
          z + mix(-6, rest.look[2] - 7.4, u),
        ],
      }
    },
    props: () => createTraffic(road.at),
    anchors,
  }

  function createTraffic(at: typeof road.at): FormationProps {
    const object = new Group()
    const haze = softGlow(PINK, 18)
    const core = softGlow('#ffd0dd', 2.6)
    for (const glow of [haze, core]) {
      glow.position.copy(road.at(0)).add(vec(0, 0.3, 0))
      object.add(glow)
    }
    const PARTS = 14
    const lights = new Lights(PARTS * 4)
    object.add(lights.mesh)
    const lift = (t: number) => at(t).add(vec(0, 0.14, 0))
    return {
      object,
      isMoving: () => true,
      update(shown, _time, age) {
        // Props come in a little after the slide does.
        const since = age + 1.55
        const u = travelled(since)
        haze.material.opacity = shown * 0.55
        haze.scale.setScalar(mix(5, 18, smooth(0, 0.8, u)))
        core.material.opacity = shown
        lights.run(
          0,
          PARTS,
          lift,
          u,
          0.09,
          0.055,
          pink,
          shown * (1 - smooth(0.985, 1, u)),
        )
        // Then the same trip again, over and over.
        for (let i = 0; i < 3; i++) {
          const trip = (since - START - DRIVE + 0.4) / 6.6 - i / 3
          const place = trip - Math.floor(trip)
          lights.run(
            PARTS * (i + 1),
            PARTS,
            lift,
            place,
            0.07,
            0.05,
            pink,
            trip < 0
              ? 0
              : shown * smooth(0, 0.05, place) * (1 - smooth(0.94, 1, place)),
          )
        }
        lights.commit()
      },
      dispose: () => disposeTree(object),
    }
  }
}

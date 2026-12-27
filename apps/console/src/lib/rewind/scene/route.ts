import {
  Color,
  CurvePath,
  Group,
  LineCurve3,
  Mesh,
  MeshBasicMaterial,
  QuadraticBezierCurve3,
  RingGeometry,
  type Vector3,
} from 'three'
import { DAY_MS } from '../dates'
import { SCENE, view } from './base'
import type { Formation, FormationOptions, FormationProps } from './formation'
import { Pieces, PINK } from './pieces'
import { disposeTree } from './props'
import {
  clamp,
  course,
  disc,
  easeInOut,
  Lights,
  mix,
  pop,
  ribbon,
  smooth,
  softGlow,
  STAGE,
  stroke,
  vec,
} from './strokes'

export interface RouteStop {
  id: string
  at: Date
}

const LINE = '#d9d9e3'
const DRAW_START = 0.35
/** Props come in this long after the slide was asked for. */
const LEAD = 1.55

/** Straight legs with round corners, like the lines on a transit map. */
function track(corners: Vector3[], radius: number) {
  const path = new CurvePath<Vector3>()
  let from = corners[0]
  for (let i = 1; i < corners.length - 1; i++) {
    const corner = corners[i]
    const toward = (other: Vector3) =>
      other.clone().sub(corner).setLength(radius).add(corner)
    const before = toward(corners[i - 1])
    const after = toward(corners[i + 1])
    path.add(new LineCurve3(from, before))
    path.add(new QuadraticBezierCurve3(before, corner, after))
    from = after
  }
  path.add(new LineCurve3(from, corners[corners.length - 1]))
  return path
}

/** Fewer stops need a shorter line. */
const STRETCH: Record<number, number> = { 1: 0.6, 2: 0.66, 3: 0.78, 4: 0.9 }

const UNITS = [60_000, 3_600_000, DAY_MS, DAY_MS * 7, DAY_MS * 30]

/** The way to the first user, one stop for each step. */
export function routeFormation(
  stops: RouteStop[],
  { phone, tall: height }: FormationOptions,
): Formation {
  const tall = Math.max(1, height)
  const count = stops.length
  const corners = phone
    ? [
        [-2.7, -3.5],
        [-2.7, -1.1],
        [-1.6, 0.3],
        [-1.6, 3.3],
      ].map(([x, y]) => vec(x, y * tall, 0))
    : [
        [-8, -1.7],
        [-3, -1.7],
        [-0.7, 0.2],
        [3.1, 0.2],
        [5, 1.75],
        [8, 1.75],
      ].map(([x, y]) => vec(x * (STRETCH[count] ?? 1), y, 0))
  const line = course(track(corners, phone ? 0.6 : 0.75), 480)

  // Stops sit where they happened, with room between them for the words.
  const span = Math.max(
    1,
    stops[count - 1].at.getTime() - stops[0].at.getTime(),
  )
  const room = Math.min(
    (phone ? 1.35 * tall : 1.8) / line.length,
    1 / Math.max(1, count - 1),
  )
  const places = [0]
  for (let i = 1; i < count; i++) {
    const share = (stops[i].at.getTime() - stops[i - 1].at.getTime()) / span
    places.push(places[i - 1] + room + (1 - room * (count - 1)) * share)
  }
  if (count === 1) places[0] = 0.5

  const anchors: Formation['anchors'] = {}
  const radius = (index: number) =>
    (index === count - 1 ? 0.52 : 0.33) * (phone ? 0.68 : 1)
  stops.forEach((stop, index) => {
    const isBelow = !phone && isStopBelow(index, count)
    anchors[stop.id] = line
      .at(places[index])
      .add(
        phone
          ? vec(radius(index) + 0.02, 0, 0)
          : vec(0, isBelow ? -radius(index) - 0.1 : radius(index) + 0.12, 0),
      )
  })

  // Streets the line runs over, made of pieces so the last slide turns into them.
  const grains = new Pieces(6000)
  const street = new Color('#5a5a69')
  const reachX = phone ? 5 : 15
  const road = (from: Vector3, to: Vector3, steps: number) =>
    stroke(
      grains,
      Array.from({ length: steps + 1 }, (_, i) =>
        from.clone().lerp(to, i / steps),
      ),
      0.0085,
      (t) => {
        const { x, y } = from.clone().lerp(to, t)
        const near =
          (1 - smooth(0.45, 1, Math.abs(x) / reachX)) *
          (1 - smooth(0.5, 1, Math.abs(y) / (5.5 * tall)))
        return near < 0.03
          ? null
          : {
              color: new Color(STAGE).lerp(street, near),
              metal: 0,
              glow: 0.5 * near,
            }
      },
    )
  for (let i = -9; i <= 9; i++) {
    road(vec(i * 1.5 - 1, -5, -0.05), vec(i * 1.5 + 2, 6, -0.05), 60)
    road(vec(-15, i * 1.05 + 0.4, -0.05), vec(15, i * 1.05 - 0.8, -0.05), 130)
  }

  // The line pulls into every stop, then on to the next.
  const legs = places
    .slice(1)
    .map((place, i) => 0.42 + (place - places[i]) * 1.7)
  const drawn = legs.reduce((sum, leg) => sum + leg, 0)
  const reached = (index: number) =>
    DRAW_START + legs.slice(0, index).reduce((sum, leg) => sum + leg, 0)
  const headAt = (age: number) => {
    let left = age - DRAW_START
    if (left <= 0) return places[0]
    for (let i = 0; i < legs.length; i++) {
      if (left < legs[i]) {
        return mix(
          places[i],
          places[i + 1],
          easeInOut(left / legs[i]) * 0.5 + smooth(0, 1, left / legs[i]) * 0.5,
        )
      }
      left -= legs[i]
    }
    return places[count - 1]
  }

  const rest = phone
    ? view([0, 0, 14.4], [0, 0, 0], 34, [0, 6])
    : view([0, 0, 19.6], [0, 0, 0], 34, [6, 104])
  const tilt = phone ? -0.16 : -0.5

  return {
    ...SCENE,
    grains,
    rotation: [tilt, 0, 0],
    view: rest,
    // Close to the head while it draws, then back to see the whole way.
    drive: (age) => {
      const since = age - LEAD
      const wide = smooth(
        DRAW_START + drawn - 1.1,
        DRAW_START + drawn + 0.7,
        since,
      )
      const head = line.at(headAt(since))
      const follow = phone ? 0.25 : 0.62
      const x = mix(head.x * follow, 0, wide)
      const y = mix(head.y * Math.cos(tilt) * follow, 0, wide)
      return {
        camera: [x, y, mix(phone ? 12.6 : 14.2, rest.camera[2], wide)],
        look: [x, y, 0],
      }
    },
    props: createLine,
    anchors,
  }

  function createLine(): FormationProps {
    const object = new Group()
    const points = Array.from({ length: 481 }, (_, i) => line.at(i / 480))
    const wide = phone ? 0.2 : 0.27
    const cut = places[Math.max(0, count - 2)]
    const layer = (
      width: number,
      color: string,
      z: number,
      order: number,
      from = 0,
    ) => {
      const first = Math.round(from * 480)
      const mesh = ribbon(
        points.slice(first).map((point) => point.clone().setZ(z)),
        width,
        color,
      )
      mesh.renderOrder = order
      object.add(mesh)
      return {
        mesh,
        show: (head: number) => {
          const steps = Math.max(0, Math.round(head * 480) - first)
          mesh.visible = steps > 0
          mesh.geometry.setDrawRange(0, steps * 6)
        },
      }
    }
    const layers = [
      layer(wide * 1.85, STAGE, 0, 1),
      layer(wide, LINE, 0.01, 2),
      layer(wide, PINK, 0.012, 3, cut),
    ]

    // A dot for every minute, hour, day or week on the way.
    const unit =
      UNITS.find((size) => span / size <= 48) ?? UNITS[UNITS.length - 1]
    const ticks: { place: number; mesh: Mesh }[] = []
    for (let i = 1; i < count; i++) {
      const from = stops[i - 1].at.getTime()
      const long = stops[i].at.getTime() - from
      const parts = Math.round(long / unit)
      const gap = ((places[i] - places[i - 1]) * line.length) / parts
      if (gap < 0.15) continue
      for (let k = 1; k < parts; k++) {
        const place = mix(places[i - 1], places[i], k / parts)
        const mesh = disc(
          phone ? 0.03 : 0.04,
          i === count - 1 ? '#ffc4d4' : '#6c6c7b',
        )
        mesh.position.copy(line.at(place)).setZ(0.02)
        mesh.renderOrder = 4
        ticks.push({ place, mesh })
        object.add(mesh)
      }
    }

    const heads = [disc(wide / 2, LINE), disc(wide / 2, PINK)]
    heads.forEach((head) => {
      head.renderOrder = 4
      object.add(head)
    })

    const stations = stops.map((_, index) => {
      const isLast = index === count - 1
      const size = radius(index)
      const group = new Group()
      const rim = disc(size + 0.09, STAGE)
      const face = disc(size, isLast ? PINK : '#ffffff')
      const eye = disc(size * 0.56, isLast ? '#ffffff' : STAGE)
      ;[rim, face, eye].forEach((mesh, level) => {
        mesh.position.z = 0.03 + level * 0.01
        mesh.renderOrder = 6 + level
        group.add(mesh)
      })
      group.position.copy(line.at(places[index]))
      object.add(group)
      return group
    })

    const end = line.at(places[count - 1])
    const glow = softGlow(PINK, phone ? 3.2 : 4.6)
    glow.position.copy(end).setZ(0.1)
    glow.renderOrder = 5
    const rings = [0, 1].map(() => {
      const ring = new Mesh(
        new RingGeometry(0.965, 1, 72),
        new MeshBasicMaterial({
          color: PINK,
          transparent: true,
          depthWrite: false,
          toneMapped: false,
        }),
      )
      ring.position.copy(end).setZ(0.02)
      ring.renderOrder = 5
      object.add(ring)
      return ring
    })
    const PARTS = 12
    const lights = new Lights(PARTS * 2)
    lights.mesh.renderOrder = 5
    object.add(glow, lights.mesh)
    const over = (t: number) => line.at(t).setZ(0.06)
    const white = new Color('#ffffff')
    const pink = new Color(PINK)
    const arrived = reached(count - 1)

    const flat: MeshBasicMaterial[] = []
    object.traverse((child) => {
      if (
        child instanceof Mesh &&
        child.material instanceof MeshBasicMaterial &&
        !rings.includes(child)
      ) {
        child.material.transparent = true
        flat.push(child.material)
      }
    })

    let progress: Record<string, number> = {}
    return {
      object,
      isMoving: () => true,
      reveal: (anchor) => progress[anchor] ?? 1,
      update(shown, _time, age) {
        const head = headAt(age)
        for (const material of flat) material.opacity = clamp(shown * 5)
        layers.forEach((part) => part.show(head))
        const tip = line.at(head)
        const isMoving = head > places[0] && age < arrived + 0.1
        heads[0].visible = isMoving && head <= cut
        heads[1].visible = isMoving && head > cut
        heads.forEach((mesh) => mesh.position.copy(tip).setZ(0.022))
        for (const { place, mesh } of ticks) {
          mesh.scale.setScalar(smooth(0, 0.02, head - place) || 0.0001)
        }

        // A light on the head while it draws, then one that keeps running.
        lights.run(
          0,
          PARTS,
          over,
          head,
          0.12,
          0.075,
          head > cut ? white : pink,
          isMoving ? shown : 0,
        )
        const trip = (age - arrived - 0.9) / 3.6
        const lap = trip - Math.floor(trip)
        const place = mix(places[0], places[count - 1], easeInOut(lap / 0.72))
        const isRunning = trip > 0 && lap < 0.72 && count > 1
        lights.run(
          PARTS,
          PARTS,
          over,
          place,
          0.1,
          0.06,
          place > cut ? white : pink,
          isRunning ? shown * smooth(0, 0.06, lap) : 0,
        )
        lights.commit()

        progress = {}
        stations.forEach((group, index) => {
          const since = age - (count === 1 ? DRAW_START : reached(index)) + 0.12
          const passed =
            isRunning && index
              ? Math.exp(-(((place - places[index]) / 0.02) ** 2)) * 0.16
              : 0
          group.scale.setScalar(
            Math.max(
              0.0001,
              pop(since / 0.5) * (1 + passed) * clamp(shown * 4),
            ),
          )
          progress[stops[index].id] = smooth(0.05, 0.45, since)
        })

        const since = age - arrived
        glow.material.opacity =
          shown * smooth(0, 0.5, since) * (0.42 + Math.sin(age * 1.7) * 0.05)
        rings.forEach((ring, index) => {
          const lapse = since - index * 0.45
          // Again every time the running light gets there.
          const again =
            trip > 0 && lap > 0.7 ? (lap - 0.7) * 3.6 - index * 0.35 : -1
          const at = again > 0 ? again : lapse
          const spread = clamp(at / 1.3)
          ring.scale.setScalar(
            radius(count - 1) * (1 + 2.6 * (1 - (1 - spread) ** 3)),
          )
          ring.material.opacity = at > 0 ? shown * (1 - spread) ** 1.5 * 0.8 : 0
        })
      },
      dispose: () => disposeTree(object),
    }
  }
}

/** Words switch sides from stop to stop, and the last one stays on top. */
export const isStopBelow = (index: number, count: number) =>
  (count - 1 - index) % 2 === 1

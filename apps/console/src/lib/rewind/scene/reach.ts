import {
  Color,
  DoubleSide,
  Group,
  Mesh,
  MeshBasicMaterial,
  type Vector3,
} from 'three'
import { PRODUCT_LABELS } from '../products'
import type { RewindProductId } from '../types'
import { SCENE, view } from './base'
import type { Formation, FormationOptions, FormationProps } from './formation'
import { noise, Pieces, PINK } from './pieces'
import { disposeTree, iconGeometries, logoGeometries } from './props'
import {
  clamp,
  disc,
  easeInOut,
  Lights,
  mix,
  pop,
  smooth,
  softGlow,
  STAGE,
  stroke,
  vec,
} from './strokes'
import type { TileIcon } from './tile-icons'

/** What an agent can work with once it is connected. */
export const REACHED = [
  { id: 'databases', icon: 'table' },
  { id: 'auth', icon: 'user' },
  { id: 'functions', icon: 'function' },
  { id: 'storage', icon: 'bucket' },
  { id: 'sites', icon: 'app' },
] as const satisfies {
  id: RewindProductId & keyof typeof PRODUCT_LABELS
  icon: TileIcon
}[]

const TRUNK = 22
const BRANCH = 9
const STEPS = 90
/** Seconds between two calls, and how long one takes there and back. */
const EVERY = 0.62
const TRIP = 3.4
const CALLS = Math.ceil(TRIP / EVERY)
const FIRST_CALL = 1.35

interface Cable {
  /** `across` is -0.5 to 0.5 over the width of the cable. */
  at: (t: number, across: number, depth: number) => Vector3
}

function icon(name: TileIcon, size: number, color: string) {
  const group = new Group()
  const material = new MeshBasicMaterial({
    color,
    toneMapped: false,
    side: DoubleSide,
  })
  if (name === 'logo') {
    for (const { geometry, scale } of logoGeometries(size)) {
      const mesh = new Mesh(geometry, material)
      mesh.scale.set(scale, -scale, scale * 0.02)
      group.add(mesh)
    }
  } else {
    for (const { geometry, at } of iconGeometries(name, size, size * 0.036)) {
      const mesh = new Mesh(geometry, material)
      if (at) mesh.position.copy(at)
      mesh.scale.z = 0.3
      group.add(mesh)
    }
  }
  return group
}

/** The agent, the project, and everything it can reach through it. */
export function reachFormation({
  phone,
  tall: height,
}: FormationOptions): Formation {
  const tall = phone ? height : 1
  const agent = phone ? vec(0, 3.05 * tall, 0) : vec(-6.4, 0, 0)
  const project = phone ? vec(0, 0.35 * tall, 0) : vec(-0.6, 0, 0)
  const ends = REACHED.map((_, index) =>
    phone
      ? vec((index - 2) * 1.52, -2.65 * tall + (tall < 1 ? 0.3 : 0), 0)
      : vec(5.6, (2 - index) * 1.17, 0),
  )
  const big = phone ? 0.66 * Math.min(1, tall + 0.12) : 0.92
  const small = phone ? 0.42 : 0.46

  const cable = (from: Vector3, to: Vector3, wide: number): Cable => ({
    at: (t, across, depth) => {
      const bend = smooth(0.08, 0.92, t)
      const spread =
        across * wide * Math.sin(Math.PI * Math.min(1, 0.18 + t * 0.64))
      return phone
        ? vec(
            mix(from.x, to.x, bend) + spread,
            mix(from.y, to.y, t),
            depth * 0.1,
          )
        : vec(
            mix(from.x, to.x, t),
            mix(from.y, to.y, bend) + spread,
            depth * 0.1,
          )
    },
  })
  const trunk = cable(agent, project, phone ? 0.6 : 0.85)
  const branches = ends.map((end) => cable(project, end, phone ? 0.2 : 0.3))

  const pink = new Color(PINK)
  const white = new Color('#ffffff')
  const quiet = new Color('#c9c9d8')
  const strands = [
    ...Array.from({ length: TRUNK }, (_, k) => ({
      cable: trunk,
      across: k / (TRUNK - 1) - 0.5,
      depth: noise(k + 1) - 0.5,
      isBranch: false,
    })),
    ...branches.flatMap((branch, index) =>
      Array.from({ length: BRANCH }, (_, k) => ({
        cable: branch,
        across: k / (BRANCH - 1) - 0.5,
        depth: noise(k + 20 + index * BRANCH) - 0.5,
        isBranch: true,
      })),
    ),
  ]

  // Laid down from the agent outwards, so the cables grow the same way.
  const grains = new Pieces(strands.length * STEPS)
  for (let i = 0; i < STEPS; i++) {
    for (const isBranch of [false, true]) {
      for (const strand of strands) {
        if (strand.isBranch !== isBranch) continue
        const from = strand.cable.at(i / STEPS, strand.across, strand.depth)
        const to = strand.cable.at((i + 1) / STEPS, strand.across, strand.depth)
        stroke(grains, [from, to], phone ? 0.01 : 0.013, () => ({
          color: pink
            .clone()
            .lerp(quiet, isBranch ? smooth(0.1, 0.7, i / STEPS) : 0)
            .multiplyScalar(0.5),
          metal: 0.1,
          glow: 0.2,
        }))
      }
    }
  }

  const anchors: Formation['anchors'] = phone
    ? {
        agent: agent.clone().add(vec(big + 0.06, 0, 0)),
        project: project.clone().add(vec(big + 0.06, 0.1, 0)),
      }
    : {
        agent: agent.clone().add(vec(0, big + 0.05, 0)),
        project: project.clone().add(vec(0, big + 0.05, 0)),
      }
  REACHED.forEach(({ id }, index) => {
    anchors[id] = ends[index]
      .clone()
      .add(phone ? vec(0, -small, 0) : vec(small + 0.04, 0, 0))
  })

  // Words line up with the circles, which float in front of the cables.
  for (const anchor of Object.values(anchors)) anchor.z = 0.3

  return {
    ...SCENE,
    isWide: true,
    grains,
    rotation: phone ? [-0.1, 0, 0] : [-0.26, 0.12, 0],
    view: phone
      ? view([0, 0, 13.8], [0, 0, 0], 34, [0, 4])
      : view([0, 0, 17.4], [0, 0, 0], 34, [14, 100]),
    props: createNodes,
    anchors,
  }

  function createNodes(): FormationProps {
    const object = new Group()
    const node = (
      at: Vector3,
      radius: number,
      name: TileIcon,
      line: string,
      ink: string,
    ) => {
      const group = new Group()
      const ring = disc(radius, line)
      const face = disc(radius - (radius > 0.6 ? 0.05 : 0.035), STAGE)
      face.position.z = 0.01
      const mark = icon(name, radius * 1.1, ink)
      mark.position.z = 0.06
      group.add(ring, face, mark)
      group.position.copy(at).setZ(0.3)
      object.add(group)
      const base = new Color(line)
      return (scale: number, flash: number) => {
        group.scale.setScalar(Math.max(0.0001, scale * (1 + flash * 0.09)))
        ring.material.color
          .copy(base)
          .lerp(radius < 0.6 ? pink : white, flash * 0.8)
      }
    }
    const showAgent = node(agent, big, 'agent', PINK, '#ffffff')
    const showProject = node(project, big, 'logo', PINK, PINK)
    const showEnds = REACHED.map(({ icon: name }, index) =>
      node(ends[index], small, name, '#e4e4ec', '#ffffff'),
    )
    const glows = [agent, project].map((at, index) => {
      const glow = softGlow(PINK, (phone ? 4.4 : 6) + index * 0.5)
      glow.position.copy(at).setZ(-0.5)
      object.add(glow)
      return glow
    })

    const HUM = 3
    const RUN = 8
    const lights = new Lights(strands.length * HUM + CALLS * RUN * 2)
    object.add(lights.mesh)
    const thin = phone ? 0.014 : 0.017
    const thick = phone ? 0.036 : 0.052

    const flash = (since: number) =>
      since < 0 ? 0 : smooth(0, 0.07, since) * Math.exp(-since * 6.5)

    let progress: Record<string, number> = {}
    return {
      object,
      isMoving: () => true,
      reveal: (anchor) => progress[anchor] ?? 1,
      update(shown, _time, age) {
        const size = clamp(shown * 4)
        // Small talk on every strand, both ways.
        strands.forEach((strand, index) => {
          const isBack = index % 2 === 1
          const pace = 0.16 + noise(index * 3.3) * 0.12
          const lap = age * pace + noise(index * 7.7)
          const t = lap - Math.floor(lap)
          const from = strand.isBranch ? 0.9 : 0.35
          lights.run(
            index * HUM,
            HUM,
            (at) =>
              strand.cable.at(
                isBack ? 1 - at : at,
                strand.across,
                strand.depth,
              ),
            t * 1.16,
            0.16,
            thin,
            strand.isBranch ? quiet : pink,
            shown * 0.62 * smooth(from, from + 0.8, age) * smooth(0, 0.1, t),
          )
        })

        // Calls run out to one product at a time and come back with an answer.
        let atAgent = 0
        let atProject = 0
        const atEnds = REACHED.map(() => 0)
        const first = strands.length * HUM
        const latest = Math.floor((age - FIRST_CALL) / EVERY)
        for (let k = 0; k < CALLS; k++) {
          const call = latest - k
          const slot = first + (((call % CALLS) + CALLS) % CALLS) * RUN * 2
          const since = age - FIRST_CALL - call * EVERY
          const isOn = call >= 0 && since < TRIP
          // Never the same product twice in a row.
          const target = (Math.max(0, call) * 2) % REACHED.length
          const across = noise(call * 5.1) * 0.7 - 0.35
          const out = since / 1.45
          const back = (since - 1.75) / 1.45
          const way = (t: number) => {
            const at = easeInOut(t) * 0.4 + t * 0.6
            return at < 0.46
              ? trunk.at(at / 0.46, across, 0.8)
              : branches[target].at((at - 0.46) / 0.54, across, 0.8)
          }
          const send = (
            offset: number,
            t: number,
            color: Color,
            isBack: boolean,
          ) =>
            lights.run(
              slot + offset,
              RUN,
              (at) => way(isBack ? 1 - at : at),
              t * 1.14,
              0.14,
              thick,
              color,
              isOn && t > 0 && t < 1.02 ? shown : 0,
            )
          send(0, out, pink, false)
          send(RUN, back, white, true)
          if (!isOn) continue
          atProject = Math.max(
            atProject,
            flash(since - 0.62),
            flash(since - 2.45),
          )
          atEnds[target] = Math.max(atEnds[target], flash(since - 1.27))
          atAgent = Math.max(atAgent, flash(since - 3.02))
        }
        lights.commit()

        showAgent(pop((age - 0.05) / 0.6) * size, atAgent)
        showProject(pop((age - 0.4) / 0.6) * size, atProject)
        showEnds.forEach((show, index) =>
          show(pop((age - 0.8 - index * 0.11) / 0.5) * size, atEnds[index]),
        )
        glows.forEach((glow, index) => {
          glow.material.opacity =
            shown *
            smooth(index * 0.35, 0.7 + index * 0.35, age) *
            (0.42 + (index ? atProject : atAgent) * 0.3)
        })
        progress = {
          agent: smooth(0.1, 0.5, age),
          project: smooth(0.45, 0.85, age),
          ...Object.fromEntries(
            REACHED.map(({ id }, index) => [
              id,
              smooth(0.85 + index * 0.11, 1.25 + index * 0.11, age),
            ]),
          ),
        }
      },
      dispose: () => disposeTree(object),
    }
  }
}

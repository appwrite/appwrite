import {
  Euler,
  Color,
  DirectionalLight,
  DoubleSide,
  Group,
  Mesh,
  MeshBasicMaterial,
  MeshPhysicalMaterial,
  MeshStandardMaterial,
  NeutralToneMapping,
  PCFShadowMap,
  PerspectiveCamera,
  Plane,
  PlaneGeometry,
  PMREMGenerator,
  PointLight,
  Quaternion,
  Raycaster,
  Scene,
  SRGBColorSpace,
  Vector2,
  Vector3,
  WebGLRenderer,
  type Texture,
} from 'three'
import type {
  Formation,
  FormationEnv,
  FormationProps,
  FormationView,
} from './formation'
import { Confetti } from './confetti'
import { noise, Pieces, PINK, STRIDE } from './pieces'
import { SEALED } from './props'
import {
  createGrainGeometry,
  createSlabGeometry,
  createSwarmUniforms,
  Swarm,
  WAVE_COUNT,
  type SwarmUniforms,
} from './swarm'

const TRAVEL_SECONDS = 2.1
const TWEAK_SECONDS = 0.45
/** Long after every scene has played out, for people who want less motion. */
const PLAYED = 60
/** Moving scenes slow down to save power when nobody moves on. */
const RESTLESS_SECONDS = 20

const ENVS: Record<FormationEnv, { pink: number; key: number }> = {
  studio: { pink: 1, key: 1 },
  soft: { pink: 0.55, key: 1.1 },
  bright: { pink: 0.35, key: 2.4 },
  neutral: { pink: 0, key: 1 },
}

/** A dark photo studio: three soft boxes and a pink strip, seen only in reflections. */
function createStudio(renderer: WebGLRenderer, name: FormationEnv): Texture {
  const { pink, key } = ENVS[name]
  const scene = new Scene()
  scene.background = new Color(0x2a2a32)
  const box = (
    width: number,
    height: number,
    color: string,
    power: number,
    at: [number, number, number],
  ) => {
    const mesh = new Mesh(
      new PlaneGeometry(width, height),
      new MeshBasicMaterial({
        color: new Color(color).multiplyScalar(power),
        side: DoubleSide,
      }),
    )
    mesh.position.set(...at)
    mesh.lookAt(0, 0, 0)
    scene.add(mesh)
  }
  box(12, 4, '#ffffff', 9 * key, [0, 9, 3])
  box(2, 9, '#dfe3ff', 3.2 * key, [-9, 2, 3])
  box(1.2, 8, '#ffffff', 4 * key, [8, 3, 5])
  box(10, 1.4, PINK, 9 * pink, [2, -7, 4])
  box(1.4, 7, PINK, 6 * pink, [9, -1, -5])
  box(14, 5, '#3a3a44', 0.8, [0, 2, -10])
  const generator = new PMREMGenerator(renderer)
  const { texture } = generator.fromScene(scene, 0.035)
  generator.dispose()
  scene.traverse((child) => {
    if (child instanceof Mesh) {
      child.geometry.dispose()
      child.material.dispose()
    }
  })
  return texture
}

/** Everything about the shot that glides from one slide to the next. */
interface Shot {
  camera: Vector3
  look: Vector3
  /** Tangent of half the field of view, for the full height of the stage. */
  lens: number
  offset: Vector2
  rotation: Vector3
  exposure: number
  key: number
  side: number
  flow: Vector3
}

const mixShot = (a: Shot, b: Shot, t: number): Shot => ({
  camera: a.camera.clone().lerp(b.camera, t),
  look: a.look.clone().lerp(b.look, t),
  lens: a.lens + (b.lens - a.lens) * t,
  offset: a.offset.clone().lerp(b.offset, t),
  rotation: a.rotation.clone().lerp(b.rotation, t),
  exposure: a.exposure + (b.exposure - a.exposure) * t,
  key: a.key + (b.key - a.key) * t,
  side: a.side + (b.side - a.side) * t,
  flow: a.flow.clone().lerp(b.flow, t),
})

export interface AnchorPoint {
  x: number
  y: number
  /** 0 when the point is behind the globe or the camera. */
  visible: number
  /** How far the scene has brought it in, 0 to 1. */
  progress: number
  /** How much closer it is than where the camera ends up. */
  scale: number
}

export interface EngineFrame {
  /** 0 while pieces fly, 1 once the slide has formed. */
  shown: number
  anchors: Record<string, AnchorPoint>
  /** Where the words start on phones, or the end of the stage. */
  floor: number
}

export interface StageRect {
  x: number
  y: number
  width: number
  height: number
}

export interface EngineOptions {
  canvas: HTMLCanvasElement
  /** In front of everything on the stage. */
  confetti: HTMLCanvasElement | null
  /** Less motion: slides fade in already formed. */
  calm: boolean
  lite: boolean
  onFrame: (frame: EngineFrame) => void
}

/** Room above the art on phones, for the lights the header wears in December. */
const PHONE_TOP = 24
/** Leaves the shape space to sway without touching the edge of a phone. */
const PHONE_SIDE = 22

const easeInOut = (t: number) =>
  t < 0.5 ? 4 * t * t * t : 1 - (2 - 2 * t) ** 3 / 2

/** One scene for the whole story. Slides are arrangements of the same pieces. */
export class RewindEngine {
  private readonly renderer: WebGLRenderer
  private readonly scene = new Scene()
  private readonly group = new Group()
  private readonly camera = new PerspectiveCamera(32, 1, 0.1, 200)
  private readonly keyLight = new DirectionalLight('#ffffff', 1.6)
  private readonly sideLight = new PointLight(PINK, 0)
  private readonly uniforms: SwarmUniforms = createSwarmUniforms()
  private readonly slabs: Swarm
  private readonly grains: Swarm
  private readonly envs = new Map<FormationEnv, Texture>()
  private readonly options: EngineOptions
  private readonly raycaster = new Raycaster()
  private readonly pointer = new Vector2(0, 0)
  private readonly tilt = new Vector2(0, 0)

  private formation: Formation | null = null
  private env: FormationEnv = 'studio'
  private props: FormationProps | null = null
  private leaving: {
    props: FormationProps
    from: number
    age: number
    at: number
  }[] = []
  private shot: Shot | null = null
  private fromShot: Shot | null = null
  private toShot: Shot | null = null
  private progress = 1
  private seconds = TRAVEL_SECONDS
  private isTravel = false
  private shown = 0
  /** Seconds since this slide was asked for, and since its props came in. */
  private slideAge = 0
  private propsAge = 0
  private width = 1
  private height = 1
  private slot: StageRect | null = null
  private phone = false
  /** Where the words start on phones. The art gets everything above them. */
  private floor = 0
  /** The part of the stage the art has on phones. */
  private left = 0
  private room = 1
  private confetti: Confetti | null = null
  /** How far the scene behind the words or the controls has faded. */
  private crop = 0
  private clock = 0
  private last = 0
  private raf = 0
  private waves: { at: Vector3; age: number }[] = []
  private isPointerIn = false
  private touched = 0
  private grip = 0
  private drag: { x: number; y: number } | null = null
  private turned = new Vector2(0, 0)
  private turnSpeed = new Vector2(0, 0)
  private isPaused = false

  constructor(options: EngineOptions) {
    this.options = options
    this.renderer = new WebGLRenderer({
      canvas: options.canvas,
      antialias: true,
      alpha: true,
      powerPreference: 'high-performance',
    })
    this.renderer.setClearColor(0x000000, 0)
    this.renderer.toneMapping = NeutralToneMapping
    this.renderer.outputColorSpace = SRGBColorSpace
    this.renderer.shadowMap.enabled = true
    this.renderer.shadowMap.type = PCFShadowMap

    this.slabs = new Swarm(
      createSlabGeometry(),
      new MeshPhysicalMaterial({
        roughness: 0.31,
        metalness: 0.72,
        clearcoat: 0.5,
        clearcoatRoughness: 0.25,
      }),
      this.uniforms,
      { grain: false, shadows: true, capacity: 720 },
    )
    this.grains = new Swarm(
      createGrainGeometry(),
      new MeshStandardMaterial({ roughness: 0.3, metalness: 0.35 }),
      this.uniforms,
      { grain: true, shadows: false, capacity: options.lite ? 14_000 : 30_000 },
    )
    this.group.add(this.slabs.mesh, this.grains.mesh)

    this.keyLight.position.set(-4, 8.5, 6.5)
    this.keyLight.castShadow = true
    const size = options.lite ? 1024 : 2048
    this.keyLight.shadow.mapSize.set(size, size)
    this.keyLight.shadow.bias = -0.0008
    Object.assign(this.keyLight.shadow.camera, {
      left: -10,
      right: 10,
      top: 10,
      bottom: -10,
    })
    this.sideLight.position.set(6, -1, 5)
    this.scene.add(this.group, this.keyLight, this.sideLight)
    this.scene.environmentIntensity = 1.1
    this.scene.environment = this.studio('studio')
    this.start()
  }

  private studio(name: FormationEnv) {
    let texture = this.envs.get(name)
    if (!texture) {
      texture = createStudio(this.renderer, name)
      this.envs.set(name, texture)
    }
    return texture
  }

  resize(
    width: number,
    height: number,
    phone: boolean,
    /** Left out, the shape stays where it is. */
    slot?: StageRect | null,
  ) {
    if (slot !== undefined) this.slot = slot
    this.width = Math.max(1, width)
    this.height = Math.max(1, height)
    this.phone = phone
    const limit = this.options.lite ? 1.75 : 2
    this.renderer.setPixelRatio(Math.min(limit, window.devicePixelRatio || 1))
    this.renderer.setSize(this.width, this.height, false)
    this.reframe()
  }

  /** Gives the art on phones everything above the words, and says how tall that is. */
  setFloor(floor: number, left = 0): number {
    this.floor = Math.max(PHONE_TOP + 120, floor)
    // Next to the words there is little height, so the art stays narrow too.
    this.room = left
      ? Math.min(this.width - left, (this.floor - PHONE_TOP) * 1.6)
      : this.width
    this.left = left ? (left + this.width - this.room) / 2 : 0
    return this.phone ? (this.floor - PHONE_TOP) / ((this.room * 420) / 390) : 1
  }

  /** How far the middle of the art is from the middle of the stage. */
  private aside() {
    return this.left ? this.left + this.room / 2 - this.width / 2 : 0
  }

  private reframe() {
    if (!this.formation) return
    this.toShot = this.frame(this.formation)
    if (this.progress >= 1) this.shot = this.toShot
  }

  /** Turn a designed view into a camera for the stage as it is now. */
  private frame(formation: Formation): Shot {
    const { view } = formation
    let designHeight: number
    const offset = new Vector2()
    if (this.slot) {
      designHeight = this.slot.height
      offset.set(
        this.slot.x + this.slot.width / 2 - this.width / 2,
        this.slot.y + this.slot.height / 2 - this.height / 2,
      )
    } else if (this.phone) {
      // As wide as the phone, unless there is too little height for that.
      const room = this.floor - PHONE_TOP
      if (formation.fit) return this.fitted(formation, formation.fit)
      const wide = (this.room * 420) / 390
      designHeight = formation.isWide ? wide : Math.min(room, wide)
      offset.set(
        this.aside() + (view.offset[0] * designHeight) / 420,
        PHONE_TOP +
          room / 2 -
          this.height / 2 +
          (view.offset[1] * designHeight) / 420,
      )
    } else {
      const scale = Math.min(this.width / 1440, this.height / 844)
      designHeight = 844 * scale
      offset.set((view.offset[0] * this.width) / 1440, view.offset[1] * scale)
    }
    return this.toShotFrom(view, designHeight, offset, formation)
  }

  /** The largest these pieces can be between the margins of this phone. */
  private fitted(
    formation: Formation,
    { at, below = 0 }: NonNullable<Formation['fit']>,
  ): Shot {
    const { view, slabs } = formation
    const eye = new Vector3(...view.camera)
    const ahead = new Vector3(...view.look).sub(eye).normalize()
    const right = ahead
      .clone()
      .cross(new Vector3(0, 1, 0))
      .normalize()
    const up = right.clone().cross(ahead)
    const turned = new Quaternion().setFromEuler(
      new Euler(...formation.rotation),
    )
    let [left, end, bottom, top] = [Infinity, -Infinity, Infinity, -Infinity]
    const point = new Vector3()
    const own = new Quaternion()
    for (let i = 0; i < (slabs?.count ?? 0); i++) {
      const piece = slabs!.data.subarray(i * STRIDE, (i + 1) * STRIDE)
      own.set(piece[4], piece[5], piece[6], piece[7])
      for (let corner = 0; corner < 8; corner++) {
        point
          .set(
            piece[8] * (corner & 1 ? 0.5 : -0.5),
            piece[9] * (corner & 2 ? 0.5 : -0.5),
            piece[10] * (corner & 4 ? 0.5 : -0.5),
          )
          .applyQuaternion(own)
        point.x += piece[0]
        point.y += piece[1]
        point.z += piece[2]
        point.applyQuaternion(turned).sub(eye)
        const depth = point.dot(ahead)
        const x = point.dot(right) / depth
        const y = point.dot(up) / depth
        left = Math.min(left, x)
        end = Math.max(end, x)
        bottom = Math.min(bottom, y)
        top = Math.max(top, y)
      }
    }
    const floor = this.floor - below
    const scale = Math.min(
      (this.room - PHONE_SIDE * 2) / (end - left),
      (floor - PHONE_TOP - 12) / (top - bottom),
    )
    const offset = new Vector2(
      this.aside() - (scale * (left + end)) / 2,
      at === 'bottom'
        ? floor - this.height / 2 + scale * bottom
        : (PHONE_TOP + floor) / 2 -
          this.height / 2 +
          (scale * (top + bottom)) / 2,
    )
    return {
      ...this.toShotFrom(view, 1, offset, formation),
      lens: this.height / 2 / scale,
    }
  }

  private toShotFrom(
    view: FormationView,
    designHeight: number,
    offset: Vector2,
    formation: Formation,
  ): Shot {
    return {
      camera: new Vector3(...view.camera),
      look: new Vector3(...view.look),
      lens: (Math.tan((view.fov * Math.PI) / 360) * this.height) / designHeight,
      offset,
      rotation: new Vector3(...formation.rotation),
      exposure: formation.exposure,
      key: formation.light[0],
      side: formation.light[1],
      flow: new Vector3(...formation.flow),
    }
  }

  /**
   * Show a formation. `travel` takes the current shape apart and builds the
   * next one from it; `tweak` slides pieces straight to their new places, for
   * the same slide with other data. `slot` pins it to a box, such as the card.
   */
  show(
    formation: Formation,
    mode: 'travel' | 'tweak',
    slot: StageRect | null = null,
  ) {
    this.slot = slot
    const isFirst = this.formation === null
    const slabs = this.slabs.bake()
    const grains = this.grains.bake()
    const uniforms = this.uniforms
    const nextSlabs = formation.slabs ?? new Pieces(1)
    const nextGrains = formation.grains ?? new Pieces(1)
    const isTravel = mode === 'travel' && !this.options.calm
    this.isTravel = isTravel
    this.seconds = isTravel ? TRAVEL_SECONDS : TWEAK_SECONDS
    if (this.options.calm) {
      this.seconds = 0.001
      if (mode === 'travel') {
        this.options.canvas.animate([{ opacity: 0 }, { opacity: 1 }], 600)
      }
    }
    this.progress = 0
    uniforms.uT.value = 0
    uniforms.uChaos.value = isTravel ? 1 : 0

    // Unhurried: the front of the next shape leads, stragglers follow.
    const travel = (wild: number) => (index: number, count: number) => ({
      start: isTravel ? (index / count) * 0.26 + noise(index) * 0.12 : 0,
      length: isTravel ? 0.6 : 1,
      wild,
    })
    const vanish = (index: number) => ({
      start: isTravel ? noise(index) * 0.16 : 0,
      length: isTravel ? 0.24 : 0.7,
      wild: 0,
    })
    const appear = (index: number) => ({
      start: isTravel ? 0.68 + noise(index) * 0.12 : 0.3,
      length: isTravel ? 0.2 : 0.7,
      wild: 0,
    })

    if (isFirst) {
      this.slabs.fly(scatter(nextSlabs), nextSlabs, travel(0.6))
      this.grains.fly(scatter(nextGrains), nextGrains, travel(0.6))
    } else {
      if (slabs.count && nextSlabs.count) {
        this.slabs.fly(slabs, nextSlabs, travel(1.5))
      } else if (slabs.count) {
        this.slabs.fly(slabs, shrink(slabs), vanish)
      } else if (nextSlabs.count) {
        this.slabs.fly(shrink(nextSlabs), nextSlabs, appear)
      } else {
        this.slabs.clear()
      }

      if (grains.count && nextGrains.count) {
        this.grains.fly(grains, nextGrains, travel(1.1))
      } else if (grains.count) {
        this.grains.fly(
          grains,
          crumble(nextSlabs, Math.min(grains.count, 14_000)),
          travel(1.1),
        )
      } else if (nextGrains.count) {
        this.grains.fly(
          crumble(slabs, nextGrains.count),
          nextGrains,
          travel(1.1),
        )
      } else {
        this.grains.clear()
      }
    }
    this.landing = { slabs: nextSlabs, grains: nextGrains }

    this.formation = formation
    this.toShot = this.frame(formation)
    if (mode === 'travel') {
      this.toShot.rotation.y += nearestTurn(
        this.shot ? this.shot.rotation.y + this.turned.x : 0,
        this.toShot.rotation.y,
      )
    }
    if (this.shot) {
      this.fromShot = {
        ...this.shot,
        rotation: this.shot.rotation
          .clone()
          .add(new Vector3(this.turned.y, this.turned.x, 0)),
      }
      if (mode === 'travel') {
        this.turned.set(0, 0)
        this.turnSpeed.set(0, 0)
      } else {
        this.fromShot.rotation.copy(this.shot.rotation)
      }
    } else {
      this.fromShot = this.toShot
      this.shot = this.toShot
    }

    uniforms.uReach.value.set(...formation.reach)
    uniforms.uPush.value.set(...formation.push)
    uniforms.uLamp.value.set(...(formation.lamp ?? [0, 0, 0, 0]))
    // A new pick lands on the water like a drop.
    this.waves =
      mode === 'tweak' && formation.flow[1] > 0
        ? [{ at: new Vector3(0, 0, 0), age: 0 }]
        : []

    if (this.props) {
      if (mode === 'tweak') this.drop(this.props)
      else {
        this.leaving.push({
          props: this.props,
          from: this.shown,
          age: this.propsAge,
          at: 0,
        })
      }
    }
    if (mode === 'travel') {
      this.slideAge = this.propsAge = this.options.calm ? PLAYED : 0
    }
    this.props = formation.props?.() ?? null
    if (this.props) {
      this.group.add(this.props.object)
      this.props.update(
        mode === 'tweak' ? this.shown : 0,
        this.clock,
        this.propsAge,
      )
    }
    if (mode === 'travel') {
      this.shown = 0
      this.confetti?.clear()
      const { confetti: paper, calm } = this.options
      this.confetti =
        formation.confetti && paper && !calm
          ? new Confetti(paper, formation.confetti, this.phone ? 90 : 190)
          : null
    }
    // Compile and reflect ahead of time, so the switch mid-flight is free.
    this.studio(formation.env)
  }

  private landing: { slabs: Pieces; grains: Pieces } | null = null

  private drop(props: FormationProps) {
    this.group.remove(props.object)
    props.dispose()
  }

  // Pointer -----------------------------------------------------------------

  pointerMove(x: number, y: number) {
    this.pointer.set((x / this.width) * 2 - 1, 1 - (y / this.height) * 2)
    this.isPointerIn = true
    this.touched = performance.now()
    if (this.drag) {
      const dx = x - this.drag.x
      const dy = y - this.drag.y
      this.turnSpeed.set(dx * 0.32, dy * 0.2)
      this.turned.x += dx * 0.005
      this.turned.y = Math.max(-0.6, Math.min(0.6, this.turned.y + dy * 0.003))
      this.drag = { x, y }
    }
  }

  pointerLeave() {
    this.isPointerIn = false
    this.touched = performance.now()
    this.drag = null
  }

  pointerDown(x: number, y: number) {
    this.pointerMove(x, y)
    if (this.formation?.turns) {
      this.drag = { x, y }
      return
    }
    this.confetti?.again()
    const at = this.pointerOnPlane()
    if (at && this.progress >= 0.9) {
      this.waves = [{ at, age: 0 }, ...this.waves].slice(0, WAVE_COUNT)
    }
  }

  pointerUp() {
    this.drag = null
  }

  private pointerOnPlane(): Vector3 | null {
    const plane = this.formation?.plane
    if (!plane || plane === 'none') return null
    this.raycaster.setFromCamera(this.pointer, this.camera)
    this.group.updateMatrixWorld()
    const surface = new Plane(
      plane === 'floor' ? new Vector3(0, 1, 0) : new Vector3(0, 0, 1),
      plane === 'floor' ? -0.4 : 0,
    ).applyMatrix4(this.group.matrixWorld)
    const hit = this.raycaster.ray.intersectPlane(surface, new Vector3())
    return hit ? this.group.worldToLocal(hit) : null
  }

  // Loop --------------------------------------------------------------------

  start() {
    this.isPaused = false
    cancelAnimationFrame(this.raf)
    this.last = performance.now()
    this.raf = requestAnimationFrame(this.tick)
  }

  stop() {
    this.isPaused = true
    cancelAnimationFrame(this.raf)
  }

  private readonly tick = (now: number) => {
    if (this.isPaused) return
    // A little early is fine: screens refresh in whole steps.
    if (now - this.last < 1000 / (this.isBusy(now) ? 60 : 30) - 4) {
      this.raf = requestAnimationFrame(this.tick)
      return
    }
    const delta = Math.min(0.05, (now - this.last) / 1000)
    this.last = now
    this.step(delta)
    this.raf = requestAnimationFrame(this.tick)
  }

  /** Pieces in flight and the pointer need every frame; the idle sway does not. */
  private isBusy(now: number) {
    return (
      this.progress < 1 ||
      this.shown < 1 ||
      this.waves.length > 0 ||
      this.confetti?.isFalling ||
      (this.slideAge < RESTLESS_SECONDS && this.props?.isMoving?.()) ||
      now - this.touched < 1500
    )
  }

  private step(delta: number) {
    const { formation, uniforms } = this
    if (!formation || !this.fromShot || !this.toShot) return
    // Time stands still for people who asked for less motion.
    if (!this.options.calm) this.clock += delta
    uniforms.uTime.value = this.clock

    if (this.progress < 1) {
      this.progress = Math.min(1, this.progress + delta / this.seconds)
      uniforms.uT.value = this.progress
      if (this.progress >= 1 && this.landing) {
        if (this.landing.slabs.count) this.slabs.settle()
        else this.slabs.clear()
        if (this.landing.grains.count) this.grains.settle()
        else this.grains.clear()
        this.landing = null
      }
    }
    if (!this.options.calm) this.slideAge += delta
    if (formation.drive) {
      const { camera, look } = formation.drive(this.slideAge)
      this.toShot.camera.set(...camera)
      this.toShot.look.set(...look)
    }
    const glide = easeInOut(this.progress)
    this.shot = mixShot(this.fromShot, this.toShot, glide)

    const wanted = formation.env
    if (wanted !== this.env && glide > 0.45) {
      this.env = wanted
      this.scene.environment = this.studio(wanted)
    }

    // Props arrive once the pieces have mostly landed.
    if (this.progress > 0.74 || this.shown > 0) {
      this.shown = Math.min(1, this.shown + delta / 0.95)
      if (!this.options.calm) this.propsAge += delta
    }
    this.props?.update(this.shown, this.clock, this.propsAge)
    if (formation.covered && this.shown >= SEALED) {
      this.slabs.cover(formation.covered)
    }
    this.leaving = this.leaving.filter((entry) => {
      entry.at += delta / 0.32
      if (entry.at >= 1) {
        this.drop(entry.props)
        return false
      }
      if (!this.options.calm) entry.age += delta
      entry.props.update(
        entry.from * (1 - entry.at) ** 2,
        this.clock,
        entry.age,
      )
      return true
    })

    // Pointer: follow smoothly, let go softly.
    const at = this.isPointerIn ? this.pointerOnPlane() : null
    const pull = Math.min(1, delta * 9)
    const target = at && this.progress > 0.85 ? 1 : 0
    this.grip += (target - this.grip) * Math.min(1, delta * 7)
    const held = uniforms.uPointer.value
    if (at) {
      if (this.grip < 0.02) held.set(at.x, at.y, at.z, 0)
      held.x += (at.x - held.x) * pull
      held.y += (at.y - held.y) * pull
      held.z += (at.z - held.z) * pull
    }
    held.w = this.grip * (this.options.calm ? 0.3 : 1)
    this.waves = this.waves.filter((wave) => (wave.age += delta) < 2.6)
    uniforms.uWaves.value.forEach((slot, index) => {
      const wave = this.waves[index]
      if (wave && !this.options.calm) {
        slot.set(wave.at.x, wave.at.y, wave.at.z, wave.age)
      } else {
        slot.w = -1
      }
    })

    if (formation.turns && !this.drag) {
      this.turned.x += (this.turnSpeed.x * delta) / 3
      this.turnSpeed.multiplyScalar(Math.exp(-delta * 2.6))
      if (this.progress >= 1 && !this.options.calm) {
        this.turned.x +=
          Math.sin(this.clock * 0.4) * (formation.spin ?? 0) * delta
      }
    }

    this.fadeWords(formation)
    const { shot } = this
    this.tilt.lerp(
      this.isPointerIn ? this.pointer : new Vector2(0, 0),
      Math.min(1, delta * 3),
    )
    const sway = this.options.calm ? 0 : 1
    this.place(this.camera, shot, this.width, this.height, glide)
    this.group.rotation.set(
      shot.rotation.x - this.tilt.y * 0.06 * sway + this.turned.y,
      shot.rotation.y +
        this.tilt.x * 0.1 * sway +
        Math.sin(this.clock * 0.35) * 0.018 * sway +
        this.turned.x,
      shot.rotation.z,
    )
    uniforms.uFlow.value.copy(shot.flow)
    this.keyLight.intensity = shot.key
    this.sideLight.intensity = shot.side
    this.renderer.toneMappingExposure = shot.exposure
    this.renderer.render(this.scene, this.camera)
    if (this.shown > 0) this.confetti?.step(delta, this.width, this.height)
    this.options.onFrame({
      shown: this.shown,
      anchors: this.project(),
      floor: this.phone ? this.floor : this.height,
    })
  }

  private fadeWords(formation: Formation) {
    const wanted = formation.isCropped ? 1 : 0
    const crop =
      Math.abs(wanted - this.crop) < 0.01
        ? wanted
        : this.crop + (wanted - this.crop) * 0.12
    if (crop === this.crop && crop === 0) return
    this.crop = crop
    const edge = this.phone ? this.floor : this.height - 68
    const soft = this.phone ? 48 : 110
    this.options.canvas.style.maskImage = crop
      ? `linear-gradient(#000 ${Math.round(edge - soft)}px, rgb(0 0 0 / ${1 - crop}) ${Math.round(edge + 4)}px)`
      : ''
  }

  private place(
    camera: PerspectiveCamera,
    shot: Shot,
    width: number,
    height: number,
    glide = 1,
  ) {
    // Step back while the pieces are in the air, so the flight stays in view.
    const back = this.isTravel ? 1 + 0.16 * Math.sin(Math.PI * glide) : 1
    camera.position
      .copy(shot.camera)
      .sub(shot.look)
      .multiplyScalar(back)
      .add(shot.look)
    camera.lookAt(shot.look)
    camera.aspect = width / height
    camera.fov = (Math.atan(shot.lens) * 360) / Math.PI
    camera.setViewOffset(
      width,
      height,
      -shot.offset.x,
      -shot.offset.y,
      width,
      height,
    )
    camera.updateMatrixWorld()
  }

  private project(): Record<string, AnchorPoint> {
    const { formation } = this
    const points: Record<string, AnchorPoint> = {}
    if (!formation) return points
    this.group.updateMatrixWorld()
    const eye = new Vector3(...formation.view.camera)
    const gaze = new Vector3(...formation.view.look).sub(eye).normalize()
    for (const [id, anchor] of Object.entries(formation.anchors)) {
      const at = anchor.clone().applyMatrix4(this.group.matrixWorld)
      let visible = 1
      if (formation.ball) {
        const facing = at
          .clone()
          .normalize()
          .dot(this.camera.position.clone().sub(at).normalize())
        visible = Math.min(1, Math.max(0, (facing + 0.06) * 8))
      }
      // Points the camera drives past must not flip to the other side.
      const ahead = -at.clone().applyMatrix4(this.camera.matrixWorldInverse).z
      visible *= Math.min(1, Math.max(0, (ahead - 2) / 3))
      const scale = at.clone().sub(eye).dot(gaze) / Math.max(0.1, ahead)
      const progress = this.props?.reveal?.(id) ?? 1
      at.project(this.camera)
      points[id] = {
        x: ((at.x + 1) / 2) * this.width,
        y: ((1 - at.y) / 2) * this.height,
        visible,
        progress,
        scale,
      }
    }
    return points
  }

  /** A still of any formation at any size, on a clear background. */
  still(formation: Formation, size: number): HTMLCanvasElement {
    const canvas = document.createElement('canvas')
    canvas.width = canvas.height = size
    const swarm = new Swarm(
      createSlabGeometry(),
      new MeshPhysicalMaterial({
        roughness: 0.31,
        clearcoat: 0.5,
        clearcoatRoughness: 0.25,
      }),
      createSwarmUniforms(),
      { grain: false, shadows: true, capacity: 400 },
    )
    if (formation.slabs) {
      swarm.fly(formation.slabs, formation.slabs, () => ({
        start: 0,
        length: 1,
        wild: 0,
      }))
    }
    const scene = new Scene()
    scene.environment = this.studio(formation.env)
    scene.environmentIntensity = 1.1
    const group = new Group()
    group.rotation.set(...formation.rotation)
    group.add(swarm.mesh)
    const key = this.keyLight.clone()
    key.intensity = formation.light[0]
    key.shadow = this.keyLight.shadow.clone()
    scene.add(group, key)
    const camera = new PerspectiveCamera(formation.view.fov, 1, 0.1, 200)
    camera.position.set(...formation.view.camera)
    camera.lookAt(...formation.view.look)

    const { renderer } = this
    const ratio = renderer.getPixelRatio()
    renderer.setPixelRatio(1)
    renderer.setSize(size, size, false)
    renderer.toneMappingExposure = formation.exposure
    renderer.render(scene, camera)
    // Same task as the render, so the drawing buffer is still intact.
    canvas.getContext('2d')?.drawImage(renderer.domElement, 0, 0)
    renderer.setPixelRatio(ratio)
    renderer.setSize(this.width, this.height, false)
    this.step(0)
    swarm.dispose()
    key.dispose()
    return canvas
  }

  dispose() {
    this.stop()
    this.confetti?.clear()
    if (this.props) this.drop(this.props)
    this.leaving.forEach(({ props }) => this.drop(props))
    this.slabs.dispose()
    this.grains.dispose()
    this.envs.forEach((texture) => texture.dispose())
    this.keyLight.dispose()
    this.renderer.dispose()
  }
}

/** Whole turns to add so the way there is the short one. */
function nearestTurn(from: number, to: number) {
  return Math.round((from - to) / (Math.PI * 2)) * Math.PI * 2
}

/** The first shape builds itself out of empty space. */
function scatter(pieces: Pieces): Pieces {
  const result = new Pieces(Math.max(1, pieces.count))
  result.count = pieces.count
  result.data.set(pieces.data.subarray(0, pieces.count * STRIDE))
  for (let i = 0; i < pieces.count; i++) {
    const o = i * STRIDE
    result.data[o] = result.data[o] * 1.5 + (noise(i) - 0.5) * 5
    result.data[o + 1] = result.data[o + 1] * 1.4 + (noise(i + 400) - 0.5) * 5
    result.data[o + 2] += (noise(i + 900) - 0.5) * 7
    for (let k = 8; k < 11; k++) result.data[o + k] = 0
  }
  return result
}

function shrink(pieces: Pieces): Pieces {
  const result = new Pieces(pieces.count)
  result.count = pieces.count
  result.data.set(pieces.data.subarray(0, pieces.count * STRIDE))
  for (let i = 0; i < pieces.count; i++) {
    for (let k = 8; k < 11; k++) result.data[i * STRIDE + k] *= 0.001
  }
  return result
}

const scratch = { at: new Vector3(), turn: new Quaternion() }

/** Grains hidden inside slabs, so slabs can turn to dust and dust to slabs. */
function crumble(slabs: Pieces, count: number): Pieces {
  const result = new Pieces(Math.max(1, count))
  if (!slabs.count) return result
  result.count = count
  const { data } = result
  for (let i = 0; i < count; i++) {
    const from = Math.floor((i * slabs.count) / count) * STRIDE
    const o = i * STRIDE
    const source = slabs.data
    scratch.turn.set(
      source[from + 4],
      source[from + 5],
      source[from + 6],
      source[from + 7],
    )
    scratch.at
      .set(
        (noise(i) - 0.5) * source[from + 8] * 0.94,
        (noise(i + 0.31) - 0.5) * source[from + 9] * 0.5,
        (noise(i + 0.67) - 0.5) * source[from + 10] * 0.94,
      )
      .applyQuaternion(scratch.turn)
    data[o] = source[from] + scratch.at.x
    data[o + 1] = source[from + 1] + scratch.at.y
    data[o + 2] = source[from + 2] + scratch.at.z
    data[o + 3] = 0
    for (let k = 4; k < 8; k++) data[o + k] = source[from + k]
    data[o + 8] = Math.min(0.06, source[from + 8] * 0.5)
    data[o + 9] = Math.min(0.05, source[from + 9] * 0.5)
    data[o + 10] = Math.min(0.03, source[from + 10] * 0.3)
    for (let k = 11; k < 16; k++) data[o + k] = source[from + k]
  }
  return result
}

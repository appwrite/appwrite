import {
  AdditiveBlending,
  CanvasTexture,
  CatmullRomCurve3,
  Color,
  CubicBezierCurve3,
  ExtrudeGeometry,
  Float32BufferAttribute,
  Group,
  InstancedMesh,
  LatheGeometry,
  Mesh,
  MeshBasicMaterial,
  MeshPhysicalMaterial,
  Object3D,
  Shape,
  ShaderMaterial,
  SphereGeometry,
  Sprite,
  SpriteMaterial,
  TubeGeometry,
  Vector2,
  Vector3,
  BackSide,
  FrontSide,
  type BufferGeometry,
  type Material,
  type Side,
} from 'three'
import { SVGLoader } from 'three/examples/jsm/loaders/SVGLoader.js'
import { PINK } from './pieces'
import type { FormationProps } from './formation'
import { TILE_ICONS, type TileIcon } from './tile-icons'

export function roundedShape(width: number, height: number, radius: number) {
  const shape = new Shape()
  const x = -width / 2
  const y = -height / 2
  shape.moveTo(x + radius, y)
  shape.lineTo(x + width - radius, y)
  shape.absarc(x + width - radius, y + radius, radius, -Math.PI / 2, 0, false)
  shape.lineTo(x + width, y + height - radius)
  shape.absarc(
    x + width - radius,
    y + height - radius,
    radius,
    0,
    Math.PI / 2,
    false,
  )
  shape.lineTo(x + radius, y + height)
  shape.absarc(
    x + radius,
    y + height - radius,
    radius,
    Math.PI / 2,
    Math.PI,
    false,
  )
  shape.lineTo(x, y + radius)
  shape.absarc(x + radius, y + radius, radius, Math.PI, Math.PI * 1.5, false)
  return shape
}

function glossy(options: {
  color: string
  roughness?: number
  clearcoat?: number
  emissive?: number
  env?: number
}) {
  return new MeshPhysicalMaterial({
    color: options.color,
    roughness: options.roughness ?? 0.32,
    metalness: 0.1,
    clearcoat: options.clearcoat ?? 1,
    clearcoatRoughness: 0.12,
    emissive: options.emissive ? options.color : '#000000',
    emissiveIntensity: options.emissive ?? 0,
    envMapIntensity: options.env ?? 1,
  })
}

export function iconGeometries(name: TileIcon, size: number, radius: number) {
  const scale = size / 24
  const { paths } = new SVGLoader().parse(
    `<svg xmlns="http://www.w3.org/2000/svg">${TILE_ICONS[name]}</svg>`,
  )
  const geometries: { geometry: BufferGeometry; at?: Vector3 }[] = []
  for (const path of paths) {
    for (const sub of path.subPaths) {
      const spaced = sub
        .getSpacedPoints(Math.max(8, Math.ceil(sub.getLength() * 2.4)))
        .map(
          (point) =>
            new Vector3((point.x - 12) * scale, -(point.y - 12) * scale, 0),
        )
      const points = spaced.filter(
        (point, index) =>
          index === 0 || point.distanceTo(spaced[index - 1]) > 1e-4,
      )
      const last = points.at(-1)
      if (!last || points.length < 2) continue
      const closed = points[0].distanceTo(last) < 1e-3
      if (closed) points.pop()
      geometries.push({
        geometry: new TubeGeometry(
          new CatmullRomCurve3(points, closed, 'centripetal'),
          points.length * 4,
          radius,
          12,
          closed,
        ),
      })
      if (!closed) {
        for (const at of [points[0], points[points.length - 1]]) {
          geometries.push({ geometry: new SphereGeometry(radius, 12, 12), at })
        }
      }
    }
  }
  return geometries
}

export function logoGeometries(size: number) {
  const { paths } = new SVGLoader().parse(
    `<svg xmlns="http://www.w3.org/2000/svg">${TILE_ICONS.logo}</svg>`,
  )
  return paths.flatMap((path) =>
    SVGLoader.createShapes(path).map((shape) => {
      const geometry = new ExtrudeGeometry(shape, {
        depth: 2.2,
        bevelEnabled: true,
        bevelSize: 0.3,
        bevelThickness: 0.4,
        bevelSegments: 5,
        curveSegments: 20,
      })
      geometry.translate(-12.2, -11, 0)
      const scale = size / 24
      return { geometry, scale }
    }),
  )
}

export function disposeTree(object: Object3D) {
  object.traverse((child) => {
    if (child instanceof Mesh || child instanceof Sprite) {
      child.geometry.dispose()
      const materials: Material[] = Array.isArray(child.material)
        ? child.material
        : [child.material]
      for (const material of materials) {
        if (material instanceof SpriteMaterial) material.map?.dispose()
        material.dispose()
      }
    }
  })
}

export function createGlow(color: string, size: number, opacity: number) {
  const canvas = document.createElement('canvas')
  canvas.width = canvas.height = 128
  const context = canvas.getContext('2d')
  if (context) {
    const fill = context.createRadialGradient(64, 64, 0, 64, 64, 64)
    fill.addColorStop(0, color)
    fill.addColorStop(0.25, `${color}88`)
    fill.addColorStop(1, `${color}00`)
    context.fillStyle = fill
    context.fillRect(0, 0, 128, 128)
  }
  const sprite = new Sprite(
    new SpriteMaterial({
      map: new CanvasTexture(canvas),
      transparent: true,
      opacity,
      depthWrite: false,
    }),
  )
  sprite.scale.set(size, size, 1)
  return sprite
}

export interface TileSpec {
  icon: TileIcon
  pink: boolean
  size: number
  position: Vector3
  rotation: [number, number, number]
  /** Not earned yet: only an outline of itself. */
  isGhost?: boolean
}

export const TILE_DEPTH = 0.3
export const TILE_CORNER = 0.27

/** How far tiles have to appear before they are closed all around. */
export const SEALED = 0.75

const overshoot = (value: number) => {
  const c = 1.4
  return 1 + (c + 1) * (value - 1) ** 3 + c * (value - 1) ** 2
}

/** The solid face that seals over a stack of slabs, with its icon pushing out. */
export function createTiles(
  tiles: TileSpec[],
  options: {
    bob?: number
    glow?: [number, number, number, number]
    /** Turns once around when it is there, to show it changed. */
    twirl?: boolean
  } = {},
): FormationProps {
  const object = new Group()
  const items = tiles.map((tile, index) => {
    const group = new Group()
    const { size } = tile
    const bevel = size * 0.055
    const shape = roundedShape(
      size - 2 * bevel,
      size - 2 * bevel,
      size * TILE_CORNER - bevel,
    )
    const geometry = new ExtrudeGeometry(shape, {
      depth: size * TILE_DEPTH - 2 * bevel,
      bevelEnabled: true,
      bevelSize: bevel,
      bevelThickness: bevel,
      bevelSegments: 8,
      curveSegments: 24,
    })
    geometry.translate(0, 0, (-size * TILE_DEPTH) / 2 + bevel)
    const body = new Mesh(
      geometry,
      tile.isGhost
        ? glossy({ color: PINK, emissive: 0.1, roughness: 0.2, env: 1.4 })
        : tile.pink
          ? glossy({
              color: PINK,
              emissive: 0.18,
              roughness: 0.42,
              clearcoat: 0.55,
              env: 0.6,
            })
          : glossy({ color: '#3b3b46', roughness: 0.38, clearcoat: 0.7 }),
    )
    body.castShadow = body.receiveShadow = !tile.isGhost
    group.add(body)

    const icon = new Group()
    const isLogo = tile.icon === 'logo'
    const material = isLogo
      ? tile.pink
        ? glossy({ color: '#f4f4f8', roughness: 0.25 })
        : glossy({ color: PINK, emissive: 0.35 })
      : glossy({ color: tile.pink ? '#f4f4f8' : '#e9e9f0', roughness: 0.25 })
    if (isLogo) {
      for (const part of logoGeometries(size * 0.52)) {
        const mesh = new Mesh(part.geometry, material)
        mesh.scale.set(part.scale, -part.scale, part.scale)
        mesh.castShadow = true
        icon.add(mesh)
      }
    } else {
      for (const part of iconGeometries(tile.icon, size * 0.54, size * 0.024)) {
        const mesh = new Mesh(part.geometry, material)
        if (part.at) mesh.position.copy(part.at)
        mesh.castShadow = true
        icon.add(mesh)
      }
    }
    const lift = size * (TILE_DEPTH / 2 + (isLogo ? 0 : 0.012))
    icon.position.z = lift
    group.add(icon)
    group.position.copy(tile.position)
    group.rotation.set(...tile.rotation)
    object.add(group)
    return { group, body, icon, material, tile, index }
  })
  let twirlFrom: number | null = null
  let glow: Sprite | null = null
  if (options.glow) {
    const [size, x, y, z] = options.glow
    glow = createGlow(PINK, size, 0)
    glow.position.set(x, y, z)
    object.add(glow)
  }

  return {
    object,
    update(shown, time) {
      object.visible = shown > 0
      // Tiles stay put until they are closed, or the slabs inside would show.
      const loose = Math.min(1, Math.max(0, (shown - SEALED) * 4))
      if (loose > 0) twirlFrom ??= time
      const turned =
        options.twirl && twirlFrom !== null
          ? 1 - (1 - Math.min(1, (time - twirlFrom) / 1.1)) ** 4
          : 1
      for (const { group, body, icon, material, tile, index } of items) {
        const lag = items.length > 1 ? index / items.length / 2 : 0
        const own = Math.min(1, Math.max(0, (shown - lag) / (1 - lag)))
        const seal = Math.min(1, own * 2.2)
        body.material.transparent = seal < 1 || tile.isGhost === true
        body.material.opacity = seal * (tile.isGhost ? 0.22 : 1)
        body.material.depthWrite = seal > 0.6 && !tile.isGhost
        group.visible = own > 0
        const push = Math.min(1, Math.max(0, own * 1.8 - 0.8))
        icon.visible = push > 0
        icon.scale.set(1, 1, Math.max(0.01, overshoot(push)))
        material.transparent = push < 1
        material.opacity = Math.min(1, push * 3)
        group.scale.setScalar(0.985 + 0.015 * own)
        group.position.y =
          tile.position.y +
          Math.sin(time * 0.9 + index * 1.1) * (options.bob ?? 0.04) * loose
        group.rotation.y = tile.rotation[1] + turned * Math.PI * 2
      }
      if (glow) glow.material.opacity = 0.32 * shown
    },
    dispose: () => disposeTree(object),
  }
}

export interface CrowdPerson {
  at: Vector3
  size: number
  turn: number
  /** Signed up already, rather than still to come. */
  isLit: boolean
}

/** The user icon in the round: shoulders with a head floating above them. */
const HEAD = { radius: 0.215, y: 0.93, tall: 1.06 }
const DEPTH = 0.66
const INSET = 0.8

/** Half a pair of shoulders from the front, as width and height. */
const BUST = new CatmullRomCurve3(
  [
    [0.43, 0],
    [0.43, 0.2],
    [0.41, 0.38],
    [0.345, 0.52],
    [0.22, 0.61],
    [0.1, 0.64],
    [0, 0.645],
  ].map(([x, y]) => new Vector3(x, y, 0)),
)

/** A point just inside a person, from two numbers between 0 and 1. */
export function crowdPoint(a: number, b: number): Vector3 {
  const angle = b * Math.PI * 2
  if (a < 0.35) {
    const y = 1 - (a / 0.35) * 2
    const flat = Math.sqrt(1 - y * y) * HEAD.radius * INSET
    return new Vector3(
      Math.cos(angle) * flat,
      HEAD.y + y * HEAD.radius * HEAD.tall * INSET,
      Math.sin(angle) * flat,
    )
  }
  const { x, y } = BUST.getPoint(0.25 + ((a - 0.35) / 0.65) * 0.75)
  return new Vector3(
    Math.cos(angle) * x * INSET,
    y - 0.05,
    Math.sin(angle) * x * DEPTH * INSET,
  )
}

/** People in the dark, drawn by the light on their heads and shoulders. */
export function createCrowd(people: CrowdPerson[]): FormationProps {
  const object = new Group()
  const body = new LatheGeometry(
    BUST.getPoints(26).map(({ x, y }) => new Vector2(Math.max(0, x), y)),
    26,
  )
  body.scale(1, 1, DEPTH)
  const head = new SphereGeometry(HEAD.radius, 24, 18)
  head.scale(1, HEAD.tall, 1)
  head.translate(0, HEAD.y, 0)
  const groups = [true, false].map((isLit) => {
    const own = people
      .map((person, index) => ({ ...person, order: index / people.length }))
      .filter((person) => person.isLit === isLit)
    const material = new ShaderMaterial({
      uniforms: {
        light: { value: new Color(isLit ? PINK : '#8b8b9c') },
        dark: { value: new Color('#19191c') },
        power: { value: isLit ? 1 : 0.42 },
        time: { value: 0 },
        pulse: { value: isLit ? 1 : 0 },
      },
      vertexShader: `varying vec3 n, v, at; varying float up;
void main() {
  vec4 world = instanceMatrix * vec4(position, 1.);
  vec4 p = modelViewMatrix * world;
  n = normalMatrix * mat3(instanceMatrix) * normal;
  v = -p.xyz; at = world.xyz; up = position.y;
  gl_Position = projectionMatrix * p;
}`,
      fragmentShader: `uniform vec3 light, dark; uniform float power, time, pulse;
varying vec3 n, v, at; varying float up;
void main() {
  vec3 m = normalize(n);
  float edge = pow(1. - max(0., dot(m, normalize(v))), 1.9);
  float top = smoothstep(-.35, .95, m.y);
  float glow = edge * (.25 + 1.5 * top) + pow(top, 3.) * .5 + .05;
  float wave = pow(max(0., sin(at.x * .55 + at.z * .4 - time * 1.1)), 4.) * pulse;
  glow *= power * (.8 + wave * .75) * smoothstep(.08, .6, up);
  vec3 color = mix(dark, light, min(1., glow)) + light * max(0., glow - 1.) * .5;
  color += vec3(1.) * pow(edge * top, 2.) * power * .55;
  gl_FragColor = vec4(color, 1.);
  #include <colorspace_fragment>
}`,
    })
    const meshes = [body, head].map((geometry) => {
      const mesh = new InstancedMesh(geometry, material, own.length)
      mesh.frustumCulled = false
      object.add(mesh)
      return mesh
    })
    return { own, meshes, material }
  })
  const pose = new Object3D()
  return {
    object,
    update(shown, time) {
      object.visible = shown > 0
      for (const { own, meshes, material } of groups) {
        material.uniforms.time.value = time
        own.forEach(({ at, size, turn, order }, index) => {
          const grown = Math.min(1, Math.max(0, shown * 2.2 - order * 1.2))
          const sway = Math.sin(time * 0.7 + index * 2.4)
          pose.position.copy(at)
          pose.rotation.set(0, turn + sway * 0.1, sway * 0.025)
          pose.scale.setScalar(grown ? size * overshoot(grown) : 0)
          pose.updateMatrix()
          for (const mesh of meshes) mesh.setMatrixAt(index, pose.matrix)
        })
        for (const mesh of meshes) mesh.instanceMatrix.needsUpdate = true
      }
    },
    dispose() {
      groups.forEach(({ meshes }) => meshes.forEach((mesh) => mesh.dispose()))
      disposeTree(object)
    },
  }
}

function createRim(
  radius: number,
  side: Side,
  power: number,
  color: string,
  strength: number,
) {
  const back = side === BackSide
  return new Mesh(
    new SphereGeometry(radius, 96, 64),
    new ShaderMaterial({
      side,
      transparent: true,
      depthWrite: false,
      uniforms: {
        c: { value: new Color(color) },
        k: { value: 0 },
      },
      vertexShader:
        'varying vec3 n, v; void main() { vec4 p = modelViewMatrix * vec4(position, 1.); n = normalize(normalMatrix * normal); v = normalize(-p.xyz); gl_Position = projectionMatrix * p; }',
      fragmentShader: `uniform vec3 c; uniform float k; varying vec3 n, v;
void main() {
  float f = ${
    back
      ? `pow(max(0., dot(n, -v)) * 1.6, ${power.toFixed(1)})`
      : `pow(1. - max(0., dot(n, v)), ${power.toFixed(1)})`
  };
  float s = .35 + .65 * smoothstep(-.7, .8, n.y * .7 + n.x * -.5);
  gl_FragColor = vec4(c, clamp(f * s * ${strength.toFixed(2)}, 0., 1.) * k);
}`,
    }),
  )
}

export function globePoint(
  latitude: number,
  longitude: number,
  radius: number,
) {
  const phi = ((90 - latitude) * Math.PI) / 180
  const theta = ((longitude + 90) * Math.PI) / 180
  return new Vector3(
    Math.sin(phi) * Math.sin(theta) * radius,
    Math.cos(phi) * radius,
    Math.sin(phi) * Math.cos(theta) * radius,
  )
}

/** The dark ball under the dots, its edge light, and arcs home. */
export function createGlobe(options: {
  radius: number
  home: [number, number]
  arcs: [number, number][]
}): FormationProps {
  const { radius } = options
  const object = new Group()
  const ball = new Mesh(
    new SphereGeometry(radius * 0.996, 96, 64),
    new MeshPhysicalMaterial({
      color: '#121216',
      roughness: 0.95,
      metalness: 0,
      envMapIntensity: 0.5,
      transparent: true,
    }),
  )
  const front = createRim(radius * 1.004, FrontSide, 3.2, '#ff8fb0', 0.75)
  const halo = createRim(radius * 1.14, BackSide, 4, PINK, 0.5)
  object.add(ball, front, halo)

  const start = globePoint(...options.home, radius * 1.02)
  const arcs = options.arcs.map(([latitude, longitude]) => {
    const end = globePoint(latitude, longitude, radius * 1.01)
    const angle = start.angleTo(end)
    const middle = start
      .clone()
      .add(end)
      .normalize()
      .multiplyScalar(radius * (1.02 + angle * 0.2))
    const lift = (point: Vector3) =>
      point
        .clone()
        .lerp(middle, 0.75)
        .normalize()
        .multiplyScalar(middle.length())
    const geometry = new TubeGeometry(
      new CubicBezierCurve3(start, lift(start), lift(end), end),
      90,
      0.011,
      8,
    )
    const colors: number[] = []
    const pink = new Color(PINK)
    const white = new Color('#ffffff')
    const total = geometry.getAttribute('position').count
    for (let i = 0; i < total; i++) {
      const along = Math.floor(i / 9) / 90
      const color = pink.clone().lerp(white, along * 0.75)
      colors.push(color.r, color.g, color.b, 0.9 - 0.55 * along)
    }
    geometry.setAttribute('color', new Float32BufferAttribute(colors, 4))
    const line = new Mesh(
      geometry,
      new MeshBasicMaterial({ vertexColors: true, transparent: true }),
    )
    const dot = new Mesh(
      new SphereGeometry(0.034, 16, 16),
      new MeshBasicMaterial({ color: '#ffffff', transparent: true }),
    )
    dot.position.copy(end)
    const light = createGlow('#ffb3c8', 0.34, 0)
    light.position.copy(end).multiplyScalar(1.01)
    object.add(line, dot, light)
    return { line, dot, light, count: geometry.index?.count ?? 0 }
  })
  const home = createGlow(PINK, 2.6, 0)
  home.position.copy(globePoint(...options.home, radius * 1.05))
  home.material.blending = AdditiveBlending
  object.add(home)

  return {
    object,
    update(shown, time) {
      object.visible = shown > 0
      const solid = Math.min(1, shown * 1.8)
      ball.material.opacity = solid
      ball.material.depthWrite = solid > 0.5
      front.material.uniforms.k.value = shown
      halo.material.uniforms.k.value = shown
      home.material.opacity = shown * (0.36 + Math.sin(time * 1.8) * 0.06)
      arcs.forEach(({ line, dot, light, count }, index) => {
        const own = Math.min(
          1,
          Math.max(0, shown * 2.4 - 1 - (index / arcs.length) * 0.4),
        )
        line.geometry.setDrawRange(0, Math.floor((count / 48) * own) * 48)
        line.visible = own > 0
        const landed = Math.min(1, Math.max(0, own * 5 - 4))
        dot.material.opacity = landed
        light.material.opacity = landed * 0.8
      })
    },
    dispose: () => disposeTree(object),
  }
}

export function createBackGlow(size: number, opacity: number, z: number) {
  const glow = createGlow(PINK, size, 0)
  glow.position.z = z
  const props: FormationProps = {
    object: glow,
    update(shown) {
      glow.visible = shown > 0
      glow.material.opacity = opacity * shown
    },
    dispose: () => disposeTree(glow),
  }
  return props
}

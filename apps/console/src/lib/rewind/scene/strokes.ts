import {
  BufferGeometry,
  CanvasTexture,
  CircleGeometry,
  Color,
  DoubleSide,
  DynamicDrawUsage,
  Float32BufferAttribute,
  InstancedBufferAttribute,
  InstancedMesh,
  LatheGeometry,
  Matrix4,
  Mesh,
  MeshBasicMaterial,
  Quaternion,
  ShaderMaterial,
  Sprite,
  SpriteMaterial,
  SRGBColorSpace,
  Vector2,
  Vector3,
} from 'three'
import { noise, type PieceLook, type Pieces } from './pieces'

export const STAGE = '#19191c'

export const vec = (x: number, y: number, z: number) => new Vector3(x, y, z)
export const mix = (a: number, b: number, t: number) => a + (b - a) * t
export const clamp = (value: number) => Math.min(1, Math.max(0, value))
/** 0 before `from`, 1 after `to`, and gentle on both ends. */
export const smooth = (from: number, to: number, value: number) => {
  const t = clamp((value - from) / (to - from))
  return t * t * (3 - 2 * t)
}
export const easeOut = (t: number) => 1 - (1 - clamp(t)) ** 3
export const easeInOut = (t: number) => {
  const at = clamp(t)
  return at < 0.5 ? 4 * at ** 3 : 1 - (2 - 2 * at) ** 3 / 2
}
/** Grows a little past its size and settles. */
export const pop = (t: number) => {
  const at = clamp(t) - 1
  return t <= 0 ? 0 : 1 + 2.6 * at ** 3 + 1.6 * at ** 2
}

const FORWARD = vec(0, 0, 1)
export const along = (direction: Vector3) =>
  new Quaternion().setFromUnitVectors(FORWARD, direction.clone().normalize())
const FLAT = along(vec(0, 1, 0))

/** A line made of pieces, so other slides can turn into it. */
export function stroke(
  pieces: Pieces,
  points: Vector3[],
  width: number,
  look: (t: number, index: number) => PieceLook | null,
) {
  for (let i = 0; i < points.length - 1; i++) {
    const paint = look(i / (points.length - 1), i)
    const step = points[i + 1].clone().sub(points[i])
    if (!paint || step.lengthSq() < 1e-10) continue
    pieces.add(
      points[i]
        .clone()
        .add(points[i + 1])
        .multiplyScalar(0.5),
      along(step),
      vec(width, width * 0.5, step.length() * 0.62),
      0,
      paint,
    )
  }
}

/** A small round light. */
export function dot(
  pieces: Pieces,
  at: Vector3,
  radius: number,
  color: Color,
  glow: number,
) {
  pieces.add(at, FLAT, vec(radius, radius, radius * 0.5), 0, {
    color,
    metal: 0,
    glow,
  })
}

const paint = (color: string) =>
  new MeshBasicMaterial({ color, side: DoubleSide, toneMapped: false })

/** A flat line facing the viewer. Its draw range decides how far it goes. */
export function ribbon(points: Vector3[], width: number, color: string) {
  const at: number[] = []
  const faces: number[] = []
  points.forEach((point, i) => {
    const step = points[Math.min(points.length - 1, i + 1)]
      .clone()
      .sub(points[Math.max(0, i - 1)])
      .normalize()
    const x = (-step.y * width) / 2
    const y = (step.x * width) / 2
    at.push(
      point.x + x,
      point.y + y,
      point.z,
      point.x - x,
      point.y - y,
      point.z,
    )
    if (i) {
      const a = i * 2 - 2
      faces.push(a, a + 1, a + 2, a + 1, a + 3, a + 2)
    }
  })
  const geometry = new BufferGeometry()
  geometry.setAttribute('position', new Float32BufferAttribute(at, 3))
  geometry.setIndex(faces)
  return new Mesh(geometry, paint(color))
}

export const disc = (radius: number, color: string) =>
  new Mesh(new CircleGeometry(radius, 56), paint(color))

/** Light without edges or bands, however large it gets. */
export function softGlow(color: string, size: number) {
  const side = 192
  const canvas = document.createElement('canvas')
  canvas.width = canvas.height = side
  const context = canvas.getContext('2d')
  if (context) {
    const image = context.createImageData(side, side)
    const { r, g, b } = new Color(color).convertLinearToSRGB()
    for (let i = 0; i < side * side; i++) {
      const x = ((i % side) + 0.5) / side - 0.5
      const y = (Math.floor(i / side) + 0.5) / side - 0.5
      const far = Math.hypot(x, y) * 2
      const strength = far < 1 ? Math.exp(-far * far * 5.5) - Math.exp(-5.5) : 0
      image.data.set(
        [
          r * 255,
          g * 255,
          b * 255,
          strength * 255 + (strength > 0.004 ? noise(i) - 0.5 : 0),
        ],
        i * 4,
      )
    }
    context.putImageData(image, 0, 0)
  }
  const map = new CanvasTexture(canvas)
  map.colorSpace = SRGBColorSpace
  const glow = new Sprite(
    new SpriteMaterial({
      map,
      transparent: true,
      opacity: 0,
      depthWrite: false,
      toneMapped: false,
    }),
  )
  glow.scale.set(size, size, 1)
  return glow
}

const scratch = {
  matrix: new Matrix4(),
  turn: new Quaternion(),
  step: new Vector3(),
  size: new Vector3(),
}

/** Streaks of light that move every frame: bright at the head, gone at the tail. */
export class Lights {
  readonly mesh: InstancedMesh
  private readonly tint: InstancedBufferAttribute
  private readonly fade: InstancedBufferAttribute
  private readonly shape: InstancedBufferAttribute

  constructor(count: number) {
    // One unit long, with a round front that parts of a longer light leave out.
    const outline = [
      [0, 0],
      [1, 0],
      [1, 0.86],
      [0.86, 0.94],
      [0.5, 0.985],
      [0, 1],
    ].map(([radius, at]) => new Vector2(radius, at))
    const geometry = new LatheGeometry(outline, 8)
    geometry.rotateX(Math.PI / 2)
    geometry.translate(0, 0, -1)
    this.tint = new InstancedBufferAttribute(new Float32Array(count * 3), 3)
    this.fade = new InstancedBufferAttribute(new Float32Array(count * 2), 2)
    this.tint.setUsage(DynamicDrawUsage)
    this.fade.setUsage(DynamicDrawUsage)
    this.shape = new InstancedBufferAttribute(new Float32Array(count * 2), 2)
    this.shape.setUsage(DynamicDrawUsage)
    geometry.setAttribute('tint', this.tint)
    geometry.setAttribute('fade', this.fade)
    geometry.setAttribute('shape', this.shape)
    this.mesh = new InstancedMesh(
      geometry,
      new ShaderMaterial({
        transparent: true,
        depthWrite: false,
        vertexShader: /* glsl */ `
          attribute vec3 tint;
          attribute vec2 fade;
          attribute vec2 shape;
          varying vec3 vTint;
          varying float vLight;
          void main() {
            vTint = tint;
            vec3 at = position;
            float along = clamp(at.z + 1., 0., 1.);
            if (shape.y < .5) {
              along = min(along / .86, 1.);
              at.xy = length(at.xy) > .01 ? normalize(at.xy) : at.xy;
            }
            at.z = along - 1.;
            at.xy *= mix(shape.x, 1., along);
            vLight = mix(fade.x, fade.y, along);
            gl_Position = projectionMatrix * modelViewMatrix * instanceMatrix * vec4(at, 1.);
          }`,
        fragmentShader: /* glsl */ `
          varying vec3 vTint;
          varying float vLight;
          void main() {
            gl_FragColor = vec4(mix(vTint, vec3(1.), smoothstep(.78, 1., vLight)), vLight);
            #include <colorspace_fragment>
          }`,
      }),
      count,
    )
    this.mesh.instanceMatrix.setUsage(DynamicDrawUsage)
    this.mesh.frustumCulled = false
    this.mesh.renderOrder = 2
  }

  /** `light` is how bright it is at the tail and at the head. */
  set(
    index: number,
    tail: Vector3,
    head: Vector3,
    width: number,
    color: Color,
    light: [number, number],
    /** Width of the tail next to the head, and whether the head is round. */
    taper = 0.4,
    isRound = true,
  ) {
    const { matrix, turn, step, size } = scratch
    step.copy(head).sub(tail)
    const length = step.length()
    if (length < 1e-5 || light[1] <= 0) {
      this.mesh.setMatrixAt(index, matrix.makeScale(0, 0, 0))
      return
    }
    turn.setFromUnitVectors(FORWARD, step.divideScalar(length))
    matrix.compose(head, turn, size.set(width, width, length))
    this.mesh.setMatrixAt(index, matrix)
    this.tint.setXYZ(index, color.r, color.g, color.b)
    this.fade.setXY(index, light[0], light[1])
    this.shape.setXY(index, taper, isRound ? 1 : 0)
  }

  hide(index: number) {
    this.mesh.setMatrixAt(index, scratch.matrix.makeScale(0, 0, 0))
  }

  /** One light bending along a path, out of `parts` streaks from `first` on. */
  run(
    first: number,
    parts: number,
    pointAt: (t: number) => Vector3,
    head: number,
    length: number,
    width: number,
    color: Color,
    strength: number,
  ) {
    let previous = pointAt(clamp(head - length))
    for (let i = 0; i < parts; i++) {
      const from = i / parts
      const to = (i + 1) / parts
      const next = pointAt(clamp(head - length * (1 - to)))
      this.set(
        first + i,
        previous,
        next,
        width * (0.3 + 0.7 * to),
        color,
        [from * from * strength, to * to * strength],
        (0.3 + 0.7 * from) / (0.3 + 0.7 * to),
        i === parts - 1,
      )
      previous = next
    }
  }

  commit() {
    this.mesh.instanceMatrix.needsUpdate = true
    this.tint.needsUpdate = true
    this.fade.needsUpdate = true
    this.shape.needsUpdate = true
  }
}

export interface Course {
  at: (t: number) => Vector3
  /** Beside the course, on the floor. */
  beside: (t: number, distance: number) => Vector3
  length: number
}

/** A curve measured once, so moving along it every frame costs nothing. */
export function course(
  curve: { getSpacedPoints: (divisions: number) => Vector3[] },
  divisions = 480,
): Course {
  const points = curve.getSpacedPoints(divisions)
  const spot = (t: number): [number, number] => {
    const place = clamp(t) * divisions
    const index = Math.min(divisions - 1, Math.floor(place))
    return [index, place - index]
  }
  const at = (t: number) => {
    const [index, rest] = spot(t)
    return points[index].clone().lerp(points[index + 1], rest)
  }
  const normals = points.map((_, index) => {
    const step = points[Math.min(divisions, index + 1)]
      .clone()
      .sub(points[Math.max(0, index - 1)])
    return vec(-step.z, 0, step.x).normalize()
  })
  return {
    at,
    beside: (t, distance) => {
      const [index, rest] = spot(t)
      return at(t).addScaledVector(
        normals[index].clone().lerp(normals[index + 1], rest),
        distance,
      )
    },
    length: points.reduce(
      (sum, point, index) =>
        index ? sum + point.distanceTo(points[index - 1]) : 0,
      0,
    ),
  }
}

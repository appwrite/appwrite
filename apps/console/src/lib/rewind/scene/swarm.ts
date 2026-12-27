import {
  BufferAttribute,
  BufferGeometry,
  DynamicDrawUsage,
  InstancedBufferAttribute,
  InstancedBufferGeometry,
  InstancedInterleavedBuffer,
  InterleavedBufferAttribute,
  Mesh,
  MeshDepthMaterial,
  RGBADepthPacking,
  Vector3,
  Vector4,
  type IUniform,
  type MeshStandardMaterial,
  type WebGLProgramParametersWithUniforms,
} from 'three'
import { HOT, noise, Pieces, STRIDE } from './pieces'

export const WAVE_COUNT = 3

/** Shared by every swarm, so slabs and grains react as one object. */
export interface SwarmUniforms extends Record<string, IUniform> {
  uT: IUniform<number>
  uTime: IUniform<number>
  uChaos: IUniform<number>
  uFlow: IUniform<Vector3>
  uPointer: IUniform<Vector4>
  uReach: IUniform<Vector3>
  uPush: IUniform<Vector4>
  /** A light held at the pointer: where from it, and how far it carries. */
  uLamp: IUniform<Vector4>
  uWaves: IUniform<Vector4[]>
  uHot: IUniform<typeof HOT>
}

export function createSwarmUniforms(): SwarmUniforms {
  return {
    uT: { value: 1 },
    uTime: { value: 0 },
    uChaos: { value: 0 },
    uFlow: { value: new Vector3() },
    uPointer: { value: new Vector4(0, 0, 0, 0) },
    uReach: { value: new Vector3(1, 1, 1) },
    uPush: { value: new Vector4(0, 0, 1, 0) },
    uLamp: { value: new Vector4(0, 0, 0, 0) },
    uWaves: {
      value: Array.from({ length: WAVE_COUNT }, () => new Vector4(0, 0, 0, -1)),
    },
    uHot: { value: HOT },
  }
}

const VERTEX_HEAD = /* glsl */ `
attribute vec4 a0, a1, a2, a3, b0, b1, b2, b3, flight;
uniform float uT, uTime, uChaos;
uniform vec3 uFlow, uReach, uHot;
uniform vec4 uPointer, uPush, uWaves[${WAVE_COUNT}];
varying vec4 vPiece;
varying float vGlow;
varying vec3 vAt, vFace;

vec3 pieceTurn(vec4 q, vec3 v) { return v + 2. * cross(q.xyz, cross(q.xyz, v) + q.w * v); }
vec4 pieceJoin(vec4 a, vec4 b) {
  return vec4(a.w * b.xyz + b.w * a.xyz + cross(a.xyz, b.xyz), a.w * b.w - dot(a.xyz, b.xyz));
}
float ringHeight(float r, float time) {
  return cos(r * 2.05 - .6 - time) * .62 * exp(-r * .2) * min(1., r / .9);
}

void pieceState(out vec3 P, out vec3 N) {
  float t = clamp((uT - flight.x) / flight.y, 0., 1.);
  float e = t < .5 ? 4. * t * t * t : 1. - pow(2. - 2. * t, 3.) / 2.;
  float arc = 4. * e * (1. - e);
  float wild = flight.w * uChaos;
  float s = flight.z, s2 = fract(s * 7.13), s3 = fract(s * 13.7);

  // Fly: leave, scatter around a shared swirl, arrive.
  vec3 at = mix(a0.xyz, b0.xyz, e);
  vec3 drift = vec3(sin(s * 6.2832 + e * 2.4), cos(s2 * 6.2832 + e * 2.), sin(s3 * 6.2832) * .8 + .7);
  at += drift * (.35 + s2 * 1.15) * arc * wild;

  vec4 q = normalize(mix(a1, dot(a1, b1) < 0. ? -b1 : b1, e));
  float spin = wild > .01 ? e * 3.14159 * (s3 > .5 ? 1. : -1.) : 0.;
  vec3 axis = normalize(vec3(sin(s * 6.2832), cos(s * 6.2832), s2 - .5));
  q = pieceJoin(vec4(axis * sin(spin), cos(spin)), q);

  vec3 size = mix(a2.xyz, b2.xyz, e) * (1. - .34 * arc * min(1., wild));
  vec4 tint = mix(a3, b3, e);
  float glow = mix(a2.w, b2.w, e);
  float extra = mix(a0.w, b0.w, e);

  // Idle life: a rolling sea, rings on water, and loose pieces that hover.
  at.y += uFlow.x * (sin(at.x * 1.3 - uTime * 1.5 + at.z * 1.7) * .06 + sin(at.x * 2.6 + uTime * 1.1 - at.z * 1.1) * .035);
  if (uFlow.y > .001) {
    float r = length(at.xz);
    float now = ringHeight(r, uTime * 1.5), still = ringHeight(r, 0.);
    at.y += uFlow.y * (now - still);
    float crest = max(0., now / (.62 * exp(-r * .2)));
    vec3 water = mix(vec3(.075, .075, .117), vec3(1.), crest * crest * exp(-r * .16) * 1.1);
    water = mix(water, uHot * .53, exp(-r * .42) * .85);
    tint.rgb = mix(tint.rgb, water, uFlow.y);
  }
  #ifdef PIECE_GRAIN
  at += uFlow.z * extra * vec3(sin(uTime * .7 + s * 20.), cos(uTime * .6 + s2 * 20.), sin(uTime * .5 + s3 * 20.)) * .16;
  #endif

  // Pointer and click.
  vec3 away = (at - uPointer.xyz) / uReach;
  float near = exp(-dot(away, away)) * uPointer.w;
  float heat = near * 1.15, push = near;
  for (int i = 0; i < ${WAVE_COUNT}; i++) {
    vec4 w = uWaves[i];
    if (w.w < 0.) continue;
    vec3 d = (at - w.xyz) * min(vec3(1.), 1. / uReach * .8);
    float ring = (length(d) - w.w * 6.5) / .6;
    float hit = exp(-ring * ring) * exp(-w.w * 1.3);
    push += hit * .9;
    heat += hit * 1.2;
  }
  vec3 out2 = length(at.xy) > .001 ? vec3(normalize(at.xy), 0.) : vec3(0.);
  at += uPush.xyz * push + out2 * uPush.w * push;
  heat = clamp(heat, 0., 1.) * step(.001, dot(abs(uPush), vec4(1.)));
  tint = mix(tint, vec4(uHot, .25), heat * .92);
  glow = mix(glow, .42, heat);

  #ifdef PIECE_GRAIN
  vec3 local = position * size;
  vec3 face = normalize(normal / max(size, vec3(1e-4)));
  #else
  vec3 half3 = size * .5;
  float r = min(extra, min(half3.x, half3.z));
  float b = min(min(.013, half3.y), r);
  float reach = r - b + b * dot(normal.xz, uv);
  vec3 local = vec3(
    position.x * (half3.x - r) + uv.x * reach,
    position.y * (half3.y - b) + b * normal.y,
    position.z * (half3.z - r) + uv.y * reach
  );
  vec3 face = normal;
  #endif
  P = at + pieceTurn(q, local);
  N = pieceTurn(q, face);
  vAt = P;
  vFace = N;
  vPiece = tint;
  vGlow = glow;
}
`

function injectVertex(
  shader: WebGLProgramParametersWithUniforms,
  lit: boolean,
) {
  shader.vertexShader = shader.vertexShader.replace(
    '#include <common>',
    `#include <common>\n${VERTEX_HEAD}`,
  )
  if (lit) {
    shader.vertexShader = shader.vertexShader
      .replace(
        '#include <beginnormal_vertex>',
        'vec3 piecePosition; vec3 objectNormal; pieceState(piecePosition, objectNormal);',
      )
      .replace('#include <begin_vertex>', 'vec3 transformed = piecePosition;')
  } else {
    shader.vertexShader = shader.vertexShader.replace(
      '#include <begin_vertex>',
      'vec3 transformed; vec3 pieceNormal; pieceState(transformed, pieceNormal);',
    )
  }
}

function dressMaterial(
  material: MeshStandardMaterial,
  uniforms: SwarmUniforms,
  grain: boolean,
) {
  if (grain) material.defines = { ...material.defines, PIECE_GRAIN: '' }
  material.onBeforeCompile = (shader) => {
    Object.assign(shader.uniforms, uniforms)
    injectVertex(shader, true)
    shader.fragmentShader = shader.fragmentShader
      .replace(
        '#include <common>',
        `#include <common>
varying vec4 vPiece;
varying float vGlow;
varying vec3 vAt, vFace;
uniform vec4 uPointer, uLamp;
uniform vec3 uHot;`,
      )
      .replace('#include <color_fragment>', 'diffuseColor.rgb *= vPiece.rgb;')
      .replace(
        '#include <metalnessmap_fragment>',
        'float metalnessFactor = vPiece.a;',
      )
      .replace(
        '#include <emissivemap_fragment>',
        `totalEmissiveRadiance += vPiece.rgb * vGlow;
        if (uLamp.w > 0.) {
          vec3 beam = uPointer.xyz + uLamp.xyz - vAt;
          float far = length(beam) / uLamp.w;
          // Bright up close, never quite out, and strongest on the sides that face it.
          float carry = exp(-far * far) + .1 / (1. + far * far);
          float facing = .3 + .7 * max(0., dot(normalize(vFace), normalize(beam)));
          totalEmissiveRadiance += uHot * carry * facing * uPointer.w * 1.35;
        }`,
      )
  }
  material.customProgramCacheKey = () => `rewind-${grain}`
}

function createDepthMaterial(uniforms: SwarmUniforms) {
  const material = new MeshDepthMaterial({ depthPacking: RGBADepthPacking })
  material.onBeforeCompile = (shader) => {
    Object.assign(shader.uniforms, uniforms)
    injectVertex(shader, false)
  }
  material.customProgramCacheKey = () => 'rewind-depth'
  return material
}

/** A rounded plate, thin in Y. Corners and bevel stay round at any size. */
export function createSlabGeometry(): BufferGeometry {
  const CORNER = 5
  const position: number[] = []
  const normal: number[] = []
  const uv: number[] = []
  const index: number[] = []
  const rim: { x: number; z: number; cos: number; sin: number }[] = []
  const corners = [
    [1, 1],
    [-1, 1],
    [-1, -1],
    [1, -1],
  ]
  corners.forEach(([x, z], corner) => {
    for (let step = 0; step <= CORNER; step++) {
      const angle = ((corner + step / CORNER) * Math.PI) / 2
      rim.push({ x, z, cos: Math.cos(angle), sin: Math.sin(angle) })
    }
  })
  const rows = [
    [-1, -90],
    [-1, -45],
    [-1, 0],
    [1, 0],
    [1, 45],
    [1, 90],
  ]
  for (const [y, tilt] of rows) {
    const flat = Math.cos((tilt * Math.PI) / 180)
    const up = Math.sin((tilt * Math.PI) / 180)
    for (const point of rim) {
      position.push(point.x, y, point.z)
      normal.push(point.cos * flat, up, point.sin * flat)
      uv.push(point.cos, point.sin)
    }
  }
  const n = rim.length
  for (let row = 0; row < rows.length - 1; row++) {
    for (let i = 0; i < n; i++) {
      const a = row * n + i
      const b = row * n + ((i + 1) % n)
      index.push(a, a + n, b, b, a + n, b + n)
    }
  }
  for (const [y, row] of [
    [-1, 0],
    [1, rows.length - 1],
  ]) {
    const center = position.length / 3
    position.push(0, y, 0)
    normal.push(0, y, 0)
    uv.push(0, 0)
    for (let i = 0; i < n; i++) {
      const a = row * n + i
      const b = row * n + ((i + 1) % n)
      if (y > 0) index.push(center, b, a)
      else index.push(center, a, b)
    }
  }
  return pack(position, normal, uv, index)
}

/** A small smooth pill, long in Z. Low-poly: it is only a few pixels wide. */
export function createGrainGeometry(): BufferGeometry {
  const RINGS = [
    [-1, 0],
    [-0.72, 0.42],
    [0, 0.5],
    [0.72, 0.42],
    [1, 0],
  ]
  const SIDES = 6
  const position: number[] = []
  const normal: number[] = []
  const uv: number[] = []
  const index: number[] = []
  for (const [z, radius] of RINGS) {
    for (let side = 0; side < SIDES; side++) {
      const angle = (side / SIDES) * Math.PI * 2
      const x = Math.cos(angle)
      const y = Math.sin(angle)
      position.push(x * radius, y * radius, z)
      const slope = z * 0.62
      const length = Math.hypot(1, slope)
      const flat = radius === 0 ? 0.05 : 1
      normal.push(
        (x * flat) / length,
        (y * flat) / length,
        radius === 0 ? z : slope / length,
      )
      uv.push(0, 0)
    }
  }
  for (let ring = 0; ring < RINGS.length - 1; ring++) {
    for (let side = 0; side < SIDES; side++) {
      const a = ring * SIDES + side
      const b = ring * SIDES + ((side + 1) % SIDES)
      index.push(a, b, a + SIDES, b, b + SIDES, a + SIDES)
    }
  }
  return pack(position, normal, uv, index)
}

function pack(
  position: number[],
  normal: number[],
  uv: number[],
  index: number[],
) {
  const geometry = new BufferGeometry()
  geometry.setAttribute(
    'position',
    new BufferAttribute(new Float32Array(position), 3),
  )
  geometry.setAttribute(
    'normal',
    new BufferAttribute(new Float32Array(normal), 3),
  )
  geometry.setAttribute('uv', new BufferAttribute(new Float32Array(uv), 2))
  geometry.setIndex(index)
  return geometry
}

/** When one piece flies: start, length, its own noise, and how wildly it goes. */
export interface Flight {
  start: number
  length: number
  wild: number
}

export class Swarm {
  readonly mesh: Mesh
  private readonly base: BufferGeometry
  private readonly uniforms: SwarmUniforms
  private geometry: InstancedBufferGeometry
  private from!: InstancedInterleavedBuffer
  private to!: InstancedInterleavedBuffer
  private flight!: InstancedBufferAttribute
  private capacity = 0
  /** The formation being flown to, without the doubles needed to get there. */
  private target = new Pieces(1)

  constructor(
    base: BufferGeometry,
    material: MeshStandardMaterial,
    uniforms: SwarmUniforms,
    options: { grain: boolean; shadows: boolean; capacity: number },
  ) {
    this.base = base
    this.uniforms = uniforms
    dressMaterial(material, uniforms, options.grain)
    this.geometry = this.allocate(options.capacity)
    this.mesh = new Mesh(this.geometry, material)
    this.mesh.frustumCulled = false
    this.mesh.castShadow = options.shadows
    this.mesh.receiveShadow = options.shadows
    if (options.shadows) {
      this.mesh.customDepthMaterial = createDepthMaterial(uniforms)
    }
  }

  get count() {
    return this.geometry.instanceCount
  }

  private allocate(capacity: number) {
    const geometry = new InstancedBufferGeometry()
    geometry.setIndex(this.base.index)
    for (const name of ['position', 'normal', 'uv']) {
      geometry.setAttribute(name, this.base.getAttribute(name))
    }
    const lane = (prefix: string) => {
      const buffer = new InstancedInterleavedBuffer(
        new Float32Array(capacity * STRIDE),
        STRIDE,
      )
      buffer.setUsage(DynamicDrawUsage)
      for (let i = 0; i < 4; i++) {
        geometry.setAttribute(
          `${prefix}${i}`,
          new InterleavedBufferAttribute(buffer, 4, i * 4),
        )
      }
      return buffer
    }
    this.from = lane('a')
    this.to = lane('b')
    this.flight = new InstancedBufferAttribute(
      new Float32Array(capacity * 4),
      4,
    )
    this.flight.setUsage(DynamicDrawUsage)
    geometry.setAttribute('flight', this.flight)
    geometry.instanceCount = 0
    this.capacity = capacity
    return geometry
  }

  private room(count: number) {
    if (count <= this.capacity) return
    const old = this.geometry
    this.geometry = this.allocate(Math.ceil(count * 1.25))
    this.mesh.geometry = this.geometry
    old.dispose()
  }

  /** Every piece exactly where it is on screen now, mirroring the shader. */
  bake(): Pieces {
    const time = this.uniforms.uT.value
    if (time >= 1) return this.target
    const chaos = this.uniforms.uChaos.value
    const count = this.geometry.instanceCount
    const result = new Pieces(count)
    result.count = count
    const a = this.from.array as Float32Array
    const b = this.to.array as Float32Array
    const f = this.flight.array as Float32Array
    const out = result.data
    const fract = (value: number) => value - Math.floor(value)
    for (let i = 0; i < count; i++) {
      const o = i * STRIDE
      const [start, length, s, wildness] = [
        f[i * 4],
        f[i * 4 + 1],
        f[i * 4 + 2],
        f[i * 4 + 3],
      ]
      const t = Math.min(1, Math.max(0, (time - start) / length))
      const e = t < 0.5 ? 4 * t * t * t : 1 - (2 - 2 * t) ** 3 / 2
      const arc = 4 * e * (1 - e)
      const wild = wildness * chaos
      const s2 = fract(s * 7.13)
      const s3 = fract(s * 13.7)
      for (let k = 0; k < STRIDE; k++) {
        out[o + k] = a[o + k] + (b[o + k] - a[o + k]) * e
      }
      const spread = (0.35 + s2 * 1.15) * arc * wild
      out[o] += Math.sin(s * 6.2832 + e * 2.4) * spread
      out[o + 1] += Math.cos(s2 * 6.2832 + e * 2) * spread
      out[o + 2] += (Math.sin(s3 * 6.2832) * 0.8 + 0.7) * spread

      const dot =
        a[o + 4] * b[o + 4] +
        a[o + 5] * b[o + 5] +
        a[o + 6] * b[o + 6] +
        a[o + 7] * b[o + 7]
      const sign = dot < 0 ? -1 : 1
      const q = [0, 0, 0, 0]
      let norm = 0
      for (let k = 0; k < 4; k++) {
        q[k] = a[o + 4 + k] + (b[o + 4 + k] * sign - a[o + 4 + k]) * e
        norm += q[k] * q[k]
      }
      norm = Math.sqrt(norm) || 1
      const [qx, qy, qz, qw] = q.map((value) => value / norm)
      const spin = wild > 0.01 ? e * 3.14159 * (s3 > 0.5 ? 1 : -1) : 0
      let ax = Math.sin(s * 6.2832)
      let ay = Math.cos(s * 6.2832)
      let az = s2 - 0.5
      const axisLength = Math.hypot(ax, ay, az)
      const sine = Math.sin(spin) / axisLength
      ax *= sine
      ay *= sine
      az *= sine
      const aw = Math.cos(spin)
      out[o + 4] = aw * qx + qw * ax + ay * qz - az * qy
      out[o + 5] = aw * qy + qw * ay + az * qx - ax * qz
      out[o + 6] = aw * qz + qw * az + ax * qy - ay * qx
      out[o + 7] = aw * qw - ax * qx - ay * qy - az * qz

      const squeeze = 1 - 0.34 * arc * Math.min(1, wild)
      out[o + 8] *= squeeze
      out[o + 9] *= squeeze
      out[o + 10] *= squeeze
    }
    return result
  }

  /**
   * Fly from one set of pieces to another. Sets of different sizes split or
   * merge, so nothing pops in or out.
   */
  fly(
    from: Pieces,
    to: Pieces,
    flight: (index: number, count: number) => Flight,
  ) {
    const count = Math.max(from.count, to.count)
    this.mesh.visible = true
    this.target = to
    this.room(count)
    this.spread(from, this.from.array as Float32Array, count)
    this.spread(to, this.to.array as Float32Array, count)
    const lane = this.flight.array as Float32Array
    for (let i = 0; i < count; i++) {
      const plan = flight(i, count)
      lane[i * 4] = plan.start
      lane[i * 4 + 1] = plan.length
      lane[i * 4 + 2] = noise(i + 0.5)
      lane[i * 4 + 3] = plan.wild
    }
    this.geometry.instanceCount = count
    this.touch()
  }

  private spread(pieces: Pieces, lane: Float32Array, count: number) {
    if (pieces.count === count) {
      lane.set(pieces.data.subarray(0, count * STRIDE))
      return
    }
    for (let i = 0; i < count; i++) {
      const source = Math.floor((i * pieces.count) / count) * STRIDE
      for (let k = 0; k < STRIDE; k++) {
        lane[i * STRIDE + k] = pieces.data[source + k]
      }
    }
  }

  /** Leaves out the last pieces of the shape, once something solid replaced them. */
  cover(count: number) {
    if (count >= this.target.count) this.mesh.visible = false
    else if (this.uniforms.uT.value >= 1) {
      this.geometry.instanceCount = this.target.count - count
    }
  }

  /** Arrived: drop the doubles that merged into their neighbours. */
  settle() {
    const { count, data } = this.target
    this.room(count)
    ;(this.from.array as Float32Array).set(data.subarray(0, count * STRIDE))
    ;(this.to.array as Float32Array).set(data.subarray(0, count * STRIDE))
    this.geometry.instanceCount = count
    this.touch()
  }

  clear() {
    this.target = new Pieces(1)
    this.geometry.instanceCount = 0
  }

  private touch() {
    const count = this.geometry.instanceCount
    for (const buffer of [this.from, this.to]) {
      buffer.clearUpdateRanges()
      buffer.addUpdateRange(0, count * STRIDE)
      buffer.needsUpdate = true
    }
    this.flight.clearUpdateRanges()
    this.flight.addUpdateRange(0, count * 4)
    this.flight.needsUpdate = true
  }

  dispose() {
    this.geometry.dispose()
    this.base.dispose()
    const { material, customDepthMaterial } = this.mesh
    if (!Array.isArray(material)) material.dispose()
    customDepthMaterial?.dispose()
  }
}

import { Color, Quaternion, Vector3 } from 'three'

/** Floats per piece: position + loose or corner, quaternion, size + glow, color + metalness. */
export const STRIDE = 16

export const PINK = '#fd366e'
/** Pink bright enough to survive the studio lighting. */
export const HOT = new Color(PINK).multiplyScalar(1.9)

export interface PieceLook {
  color: Color
  metal?: number
  /** Self-lit share of the color. */
  glow?: number
}

/** A growing list of pieces packed the way the GPU reads them. */
export class Pieces {
  data: Float32Array
  count = 0

  constructor(capacity = 512) {
    this.data = new Float32Array(capacity * STRIDE)
  }

  private room(count: number) {
    if (count * STRIDE <= this.data.length) return
    const next = new Float32Array(
      Math.max(count, this.data.length / 8) * STRIDE,
    )
    next.set(this.data)
    this.data = next
  }

  /** `extra` is the corner radius of a slab, or how loosely a grain floats. */
  add(
    position: Vector3,
    rotation: Quaternion,
    size: Vector3,
    extra: number,
    look: PieceLook,
  ) {
    this.room(this.count + 1)
    const o = this.count * STRIDE
    const { data } = this
    data[o] = position.x
    data[o + 1] = position.y
    data[o + 2] = position.z
    data[o + 3] = extra
    data[o + 4] = rotation.x
    data[o + 5] = rotation.y
    data[o + 6] = rotation.z
    data[o + 7] = rotation.w
    data[o + 8] = size.x
    data[o + 9] = size.y
    data[o + 10] = size.z
    data[o + 11] = look.glow ?? 0
    data[o + 12] = look.color.r
    data[o + 13] = look.color.g
    data[o + 14] = look.color.b
    data[o + 15] = look.metal ?? 0.72
    this.count += 1
  }
}

/** Repeatable noise from 0 to 1, so the same data always draws the same shape. */
export function noise(seed: number): number {
  const value = Math.sin(seed * 127.1 + 311.7) * 43758.5453
  return value - Math.floor(value)
}

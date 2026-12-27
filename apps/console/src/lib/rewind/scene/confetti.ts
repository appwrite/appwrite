import { Color } from 'three'
import { noise } from './pieces'

const GRAVITY = 110
const SHADES = 6

/** The rewind_ cursor, one unit wide. */
const OUTLINE = [
  [-0.43, -0.19],
  [0.5, -0.19],
  [0.43, 0.19],
  [-0.5, 0.19],
]

/**
 * Paper falling in front of the whole stage. It has a canvas of its own,
 * because the 3D scene sits behind the words and the buttons.
 */
export class Confetti {
  private readonly context: CanvasRenderingContext2D | null
  private readonly pieces
  private age = 0
  isFalling = true

  constructor(
    private readonly canvas: HTMLCanvasElement,
    colors: string[],
    count: number,
  ) {
    this.context = canvas.getContext('2d')
    // Paper gets a little darker as it turns away, never black.
    const paints = colors.map((color) =>
      Array.from({ length: SHADES }, (_, shade) =>
        new Color(color)
          .multiplyScalar(0.55 + (0.45 * shade) / (SHADES - 1))
          .getStyle(),
      ),
    )
    this.pieces = Array.from({ length: count }, (_, index) => {
      const depth = noise(index + 0.7)
      return {
        paint: paints[index % paints.length],
        x: noise(index + 0.1),
        size: 16 + depth * 22,
        // Most of it at once, then a few stragglers.
        delay: noise(index + 0.3) ** 1.8 * 2.2,
        speed: 130 + depth * 110,
        sway: 14 + noise(index + 0.5) * 34,
        phase: noise(index + 0.6) * Math.PI * 2,
        spin: (noise(index + 0.8) - 0.5) * 9,
      }
    })
  }

  again() {
    if (this.isFalling) return
    this.isFalling = true
    this.age = 0
  }

  step(delta: number, width: number, height: number) {
    const { canvas, context } = this
    if (!this.isFalling || !context) return
    const ratio = Math.min(2, window.devicePixelRatio || 1)
    const across = Math.round(width * ratio)
    const down = Math.round(height * ratio)
    if (canvas.width !== across || canvas.height !== down) {
      canvas.width = across
      canvas.height = down
    }
    this.clear()
    this.age += delta
    let left = 0
    for (const piece of this.pieces) {
      const fall = Math.max(0, this.age - piece.delay)
      const y = (piece.speed + GRAVITY * Math.min(1.4, fall)) * fall - 40
      if (y > height + 40) continue
      left += 1
      const wave = Math.sin(fall * 2.4 + piece.phase)
      const tumble = piece.phase + fall * piece.spin
      const [sx, cx] = [Math.sin(tumble), Math.cos(tumble)]
      const [sy, cy] = [
        Math.sin(fall * piece.spin * 0.6),
        Math.cos(fall * piece.spin * 0.6),
      ]
      const [sz, cz] = [Math.sin(wave * 0.7), Math.cos(wave * 0.7)]
      const scale = piece.size * ratio
      // A sheet turned in space, seen straight on.
      context.setTransform(
        cy * cz * scale,
        (cx * sz + sx * sy * cz) * scale,
        -cy * sz * scale,
        (cx * cz - sx * sy * sz) * scale,
        (piece.x * width + wave * piece.sway) * ratio,
        y * ratio,
      )
      context.fillStyle =
        piece.paint[Math.round(Math.abs(cx * cy) * (SHADES - 1))]
      context.beginPath()
      for (const [px, py] of OUTLINE) context.lineTo(px, py)
      context.fill()
    }
    this.isFalling = left > 0
  }

  clear() {
    this.context?.setTransform(1, 0, 0, 1, 0, 0)
    this.context?.clearRect(0, 0, this.canvas.width, this.canvas.height)
  }
}

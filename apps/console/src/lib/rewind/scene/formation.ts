import type { Object3D, Vector3 } from 'three'
import type { Pieces } from './pieces'

/** Designed on a 1440 by 844 stage, or 390 by 420 on phones. */
export interface FormationView {
  camera: [number, number, number]
  look: [number, number, number]
  fov: number
  /** Pixels from the middle of the design stage. */
  offset: [number, number]
}

/** Meshes that are not pieces, such as a glass globe or an icon. */
export interface FormationProps {
  object: Object3D
  /**
   * `shown` runs from 0 to 1 as they appear and back as they leave. `age` is
   * how many seconds ago they first did, for scenes that play out over time.
   */
  update: (shown: number, time: number, age: number) => void
  /** How far the text on an anchor has come in, when it waits for its turn. */
  reveal?: (anchor: string) => number
  /** Needs every frame while this is true. */
  isMoving?: () => boolean
  dispose: () => void
}

export type FormationEnv = 'studio' | 'soft' | 'bright' | 'neutral'

export interface Formation {
  slabs: Pieces | null
  grains: Pieces | null
  view: FormationView

  /**
   * On phones the pieces are measured and scaled to the room there is, so no
   * screen cuts them off. `below` leaves pixels for text under them.
   */
  fit?: { at: 'middle' | 'bottom'; below?: number }
  /** As wide as the phone however little height there is. */
  isWide?: boolean
  /** Reaches past the art, so it fades out above the words or the controls. */
  isCropped?: boolean
  /** Where the camera is a number of seconds into the slide. */
  drive?: (age: number) => Pick<FormationView, 'camera' | 'look'>
  rotation: [number, number, number]
  env: FormationEnv
  exposure: number
  /** Studio key light and the pink light at the side. */
  light: [number, number]
  /** Rolling sea, rings on water, loose pieces. */
  flow: [number, number, number]
  /** How pieces answer the pointer: a direction, plus how much they push outwards. */
  push: [number, number, number, number]
  /** How far the pointer reaches on each axis. */
  reach: [number, number, number]
  /** The plane the pointer is read on. */
  plane: 'front' | 'floor' | 'none'
  /** Lights pieces from the pointer instead of moving them: its offset, and how far it carries. */
  lamp?: [number, number, number, number]
  /** Drag to turn. */
  turns?: boolean
  /** Turns by itself, in radians per second. */
  spin?: number
  props?: () => FormationProps
  /** The last slabs that end up inside solid tiles, which then move without them. */
  covered?: number
  /** Colors of the paper thrown over the stage once this has formed. */
  confetti?: string[]
  anchors: Record<string, Vector3>
  /** Anchors sit on a ball and hide behind it. */
  ball?: number
}

export interface FormationOptions {
  phone: boolean
  /** Height of the room for the art on phones, as a share of the designed one. */
  tall: number
  /** Fewer grains for phones and weak graphics. */
  lite: boolean
}

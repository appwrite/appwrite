import type { Formation, FormationView } from './formation'

export const BASE: Omit<Formation, 'view'> = {
  slabs: null,
  grains: null,
  rotation: [0, 0, 0],
  env: 'studio',
  exposure: 1,
  light: [1.6, 0],
  flow: [0, 0, 0],
  push: [0, 0, 1.35, 0],
  reach: [0.85, 1.3, 1],
  plane: 'front',
  anchors: {},
}

/** Scenes that move by themselves leave the pointer alone. */
export const SCENE: typeof BASE = {
  ...BASE,
  push: [0, 0, 0, 0],
  plane: 'none',
}

export const view = (
  camera: FormationView['camera'],
  look: FormationView['look'],
  fov: number,
  offset: FormationView['offset'],
): FormationView => ({ camera, look, fov, offset })

import type { RewindFormatId } from './types'

// Card sizes only. The shared card's route reads them for its meta tags, so
// this module is in the route tree every page loads: keep the drawing code
// (`card-canvas`) out of its imports.

export interface CardLayout {
  /** The grid the image is drawn on, on screen and in the file. */
  width: number
  height: number
  /** Pixels per grid unit in the file. */
  scale: number
  /** How much bigger than on the portrait card the text is. */
  zoom: number
  /** What is left inside the margins. */
  area: { x: number; y: number; width: number; height: number }
}

/** One card, laid out again for every place people post it. */
export const CARD_LAYOUTS: Record<RewindFormatId, CardLayout> = {
  card: {
    width: 540,
    height: 675,
    scale: 4,
    zoom: 1,
    area: { x: 32, y: 34, width: 476, height: 609 },
  },
  // Apps cover the top and bottom of a story with their own controls.
  story: {
    width: 540,
    height: 960,
    scale: 3,
    zoom: 1.08,
    area: { x: 32, y: 92, width: 476, height: 780 },
  },
  landscape: {
    width: 1200,
    height: 675,
    scale: 2.4,
    zoom: 1.34,
    area: { x: 48, y: 48, width: 1104, height: 579 },
  },
}

/** The wide card at the size social networks show it. */
export const SHARED_CARD = {
  width: CARD_LAYOUTS.landscape.width,
  height: CARD_LAYOUTS.landscape.height,
}

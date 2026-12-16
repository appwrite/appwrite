import { BEEP_HEADER_PROMO_BANNER_ID, getConsoleBannerById } from './catalog'
import { isConsoleBannerVisible } from './visibility'

const BEEP_HEADER_PROMO_BANNER = getConsoleBannerById(
  BEEP_HEADER_PROMO_BANNER_ID,
)!

/** Beep registers every phone it runs on as a push target on the account. */
export function usesBeep(
  account:
    | { targets?: ReadonlyArray<{ providerType: string }> }
    | null
    | undefined,
): boolean {
  return (
    account?.targets?.some((target) => target.providerType === 'push') ?? false
  )
}

/**
 * Whether the header phone shows: during its week on Cloud, until dismissed,
 * and never to someone whose account already gets Beep's pushes. A debug
 * preview shows it regardless.
 */
export function isBeepHeaderPromoVisible(options: {
  preview: boolean
  /** This promo, or the Beep promotion in the notifications popover. */
  dismissed: boolean
  usesBeep: boolean
  now?: Date
  cloud?: boolean
}): boolean {
  if (options.preview) return true
  if (options.usesBeep) return false
  return isConsoleBannerVisible(BEEP_HEADER_PROMO_BANNER, {
    now: options.now,
    dismissed: options.dismissed,
    cloud: options.cloud,
  })
}

/**
 * Timing of the phone's buzz. Each burst tilts the phone to a new resting
 * angle and pulses twice. It buzzes `maxBursts` times as the header loads,
 * then only on hover, so it never nags.
 */
export const BEEP_HEADER_BUZZ = {
  firstMs: 1500,
  cycleMs: 4200,
  maxBursts: 2,
  pulseMs: 260,
  pulseGapMs: 380,
  /** A buzz runs this long, so a hover and the timer never overlap. */
  minGapMs: 900,
} as const

const RESTING_ANGLES = [-6, 5, -3, 7, -5, 3, -7, 4] as const

/** The angle, in degrees, the phone settles at after a burst. */
export function beepHeaderRestingAngle(burst: number): number {
  const count = RESTING_ANGLES.length
  return RESTING_ANGLES[((burst % count) + count) % count]
}

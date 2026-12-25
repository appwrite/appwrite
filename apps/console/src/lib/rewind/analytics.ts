import type { AnalyticsProps } from '@/lib/analytics'

/**
 * Rewind analytics: one event per moment, sent to Plausible and Appwrite
 * Analytics. The stage adds `card` (the kind of card they have) to its events.
 * No event carries a name, a project or anything drawn on the card.
 */
export const REWIND_EVENTS = {
  /** The strip above the Console showed up. Its clicks are catalog actions. */
  bannerShown: 'Rewind Banner Shown',
  /** The story left the opening. */
  started: 'Rewind Started',
  /** `slide`, `step`. Once per slide, so the last one is where they left. */
  slideViewed: 'Rewind Slide Viewed',
  /** They went from the opening to the card. */
  skipped: 'Rewind Skipped',
  /** They reached the card and saw every slide before it. */
  finished: 'Rewind Finished',
  /** `goal`: their pick for 2027. */
  goalPicked: 'Rewind Goal Picked',
  /** `app`, `framework`. */
  projectCreated: 'Rewind Project Created',
  /** `target`: x, linkedin, link, image, download, copy. `format`. */
  shared: 'Rewind Shared',
  /** `from`: shared-card or rewind. A new account after a visit. */
  signedUp: 'Rewind Signed Up',
} as const

export type RewindEvent = (typeof REWIND_EVENTS)[keyof typeof REWIND_EVENTS]

export type RewindTrack = (event: RewindEvent, props?: AnalyticsProps) => void

type VisitSource = 'shared-card' | 'rewind'

const VISIT_KEY = 'rewind-2026-visit'
const VISIT_LIFETIME = 7 * 24 * 60 * 60 * 1000
/** Accounts are dated by the server, visits by the browser. */
const CLOCK_SLACK = 60 * 1000

function readVisit(now: number): { from: VisitSource; at: number } | null {
  try {
    const visit = JSON.parse(localStorage.getItem(VISIT_KEY) ?? 'null')
    return visit && now - visit.at < VISIT_LIFETIME ? visit : null
  } catch {
    return null
  }
}

/** Remembers what brought a guest here. A shared card keeps the credit. */
export function rememberRewindVisit(from: VisitSource, now = Date.now()): void {
  const visit = readVisit(now)
  if (visit && (visit.from === from || visit.from === 'shared-card')) return
  try {
    localStorage.setItem(
      VISIT_KEY,
      JSON.stringify({ from, at: visit?.at ?? now }),
    )
  } catch {
    // Without storage the sign-up is not credited to Rewind.
  }
}

/** What led to this account, if it was made after a visit. Counts once. */
export function takeRewindSignUp(
  createdAt: string,
  now = Date.now(),
): VisitSource | null {
  const visit = readVisit(now)
  if (!visit) return null
  try {
    localStorage.removeItem(VISIT_KEY)
  } catch {
    return null
  }
  return Date.parse(createdAt) >= visit.at - CLOCK_SLACK ? visit.from : null
}

import { Query, type Models } from '@appwrite.io/console'

/** Free organizations are warned once credits are this close to expiring. */
export const CREDITS_EXPIRY_ALERT_DAYS = 30

/** A dismissed alert comes back once this close to the expiry. */
export const CREDITS_EXPIRY_FINAL_DAYS = 3

/** Orgs hold a handful of credits; this covers every row in the window. */
export const CREDITS_EXPIRY_QUERY_LIMIT = 25

const DAY_MS = 24 * 60 * 60 * 1000

type CreditRow = Pick<Models.Credit, 'credits' | 'expiration' | 'status'>

export type ExpiringCredits = {
  /** Unused balance that expires on the soonest expiry day. */
  amount: number
  /** When the soonest unused credit expires. */
  expiresAt: Date
  /** Calendar days left in the viewer's time zone (0 = today). */
  daysLeft: number
  /** `final` from {@link CREDITS_EXPIRY_FINAL_DAYS} days out, else `early`. */
  stage: 'early' | 'final'
}

/** Unused, enabled credits that expire inside the alert window, soonest first. */
export function expiringCreditsQueries(now: Date): string[] {
  const until = new Date(now.getTime() + CREDITS_EXPIRY_ALERT_DAYS * DAY_MS)
  return [
    Query.greaterThan('expiration', now.toISOString()),
    Query.lessThanEqual('expiration', until.toISOString()),
    Query.greaterThan('credits', 0),
    Query.orderAsc('expiration'),
    Query.limit(CREDITS_EXPIRY_QUERY_LIMIT),
  ]
}

function startOfLocalDay(date: Date): number {
  return new Date(date.getFullYear(), date.getMonth(), date.getDate()).getTime()
}

function calendarDaysBetween(from: Date, to: Date): number {
  return Math.round((startOfLocalDay(to) - startOfLocalDay(from)) / DAY_MS)
}

/**
 * The soonest batch of credits that expires inside the alert window, or null.
 * Credits that expire on the same calendar day are one batch, so the amount
 * shown is exactly what is lost on that date.
 */
export function summarizeExpiringCredits(
  credits: readonly CreditRow[],
  now: Date,
): ExpiringCredits | null {
  const windowEnd = now.getTime() + CREDITS_EXPIRY_ALERT_DAYS * DAY_MS

  const live = credits
    .filter((credit) => credit.status !== 'disabled' && credit.credits > 0)
    .map((credit) => ({
      amount: credit.credits,
      expiresAt: new Date(credit.expiration),
    }))
    .filter(({ expiresAt }) => {
      const ms = expiresAt.getTime()
      return Number.isFinite(ms) && ms > now.getTime() && ms <= windowEnd
    })
    .sort((a, b) => a.expiresAt.getTime() - b.expiresAt.getTime())

  const soonest = live[0]
  if (!soonest) return null

  const soonestDay = startOfLocalDay(soonest.expiresAt)
  const amount = live
    .filter(({ expiresAt }) => startOfLocalDay(expiresAt) === soonestDay)
    .reduce((sum, credit) => sum + credit.amount, 0)

  const daysLeft = calendarDaysBetween(now, soonest.expiresAt)
  const stage: ExpiringCredits['stage'] =
    daysLeft <= CREDITS_EXPIRY_FINAL_DAYS ? 'final' : 'early'

  return { amount, expiresAt: soonest.expiresAt, daysLeft, stage }
}

/**
 * `console.dismissedBanners` id. It changes with the batch and the stage, so a
 * dismissal hides only this warning: the final reminder and the next batch
 * still show.
 */
export function creditsExpiryBannerId(
  organizationId: string,
  credits: Pick<ExpiringCredits, 'expiresAt' | 'stage'>,
): string {
  const day = credits.expiresAt.toISOString().slice(0, 10)
  return `credits-expiry-${organizationId}-${day}-${credits.stage}`
}

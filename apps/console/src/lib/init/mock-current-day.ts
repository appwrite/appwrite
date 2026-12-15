import { getLaunchWeekLastDay } from './types'

/** Controlled Init "current day" value for before launch week starts. */
export const INIT_MOCK_DAY_BEFORE = 0

export const INIT_LAUNCH_WEEK_DAY_COUNT = 5

/** The longest Init: Init 5 runs five launch days plus "One more thing". */
export const INIT_MAX_EVENT_DAY_COUNT = 6

/** Org promo banner stays visible this many days after the event ends. */
export const INIT_ORG_PROMO_BANNER_DAYS_AFTER_EVENT = 7

type InitDayCountSource = {
  days: ReadonlyArray<{ day: number; label?: string; surprise?: boolean }>
}

/**
 * Default Init current day when debug localStorage has no override.
 * Days never unlock from the calendar, even once the event dates arrive.
 * Bump this (1, 2, 3, 4, 5, then the day after the last one for the recap;
 * Init 5: 6 for One more thing, 7 for the recap) when ready to reveal a day:
 * when that day's launch event starts (Init 5: 8:00 PT), since the
 * countdowns end then, not at midnight. One more bump closes the event: the
 * recap stays and the promo banner comes down (Init 5: 8).
 */
export function getInitMockCurrentDayDefault(): number {
  return 8
}

/** Every day the event unlocks, its surprise day included. */
export function getInitEventDayCount(event?: InitDayCountSource): number {
  const count = event?.days.reduce((max, day) => Math.max(max, day.day), 0)
  return count || INIT_LAUNCH_WEEK_DAY_COUNT
}

export function getInitMockDayAfter(
  dayCount = INIT_LAUNCH_WEEK_DAY_COUNT,
): number {
  return dayCount + 1
}

/** Value for when the org promo banner is hidden (7+ days after the event). */
export function getInitMockDayBannerExpired(
  dayCount = INIT_LAUNCH_WEEK_DAY_COUNT,
): number {
  return getInitMockDayAfter(dayCount) + 1
}

export function getInitMockCurrentDayMax(
  dayCount = INIT_LAUNCH_WEEK_DAY_COUNT,
): number {
  return getInitMockDayBannerExpired(dayCount)
}

/** Stored days are checked against the longest event, whichever is shown. */
export function isValidInitMockCurrentDay(
  day: number,
  dayCount = INIT_MAX_EVENT_DAY_COUNT,
): boolean {
  return (
    Number.isInteger(day) &&
    day >= INIT_MOCK_DAY_BEFORE &&
    day <= getInitMockCurrentDayMax(dayCount)
  )
}

export function formatInitMockCurrentDay(
  day: number,
  event?: InitDayCountSource,
): string {
  const dayCount = getInitEventDayCount(event)
  if (day === INIT_MOCK_DAY_BEFORE) return 'Before event (all days locked)'
  if (day === getInitMockDayAfter(dayCount)) {
    return 'Simulates after the event. Recap mode with all days unlocked.'
  }
  if (day >= getInitMockDayBannerExpired(dayCount)) {
    return '7+ days after event. Org promo banner hidden.'
  }
  const entry = event?.days.find((candidate) => candidate.day === day)
  if (entry?.label) return `${entry.label}, after day ${day - 1}`
  const weekDays =
    (event && getLaunchWeekLastDay(event.days)) || INIT_LAUNCH_WEEK_DAY_COUNT
  return `Day ${day} of ${weekDays}`
}

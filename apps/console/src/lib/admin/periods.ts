/**
 * Local days and hours the Admin charts count by. A period is named by its
 * start and runs until the next one; the last is still going on.
 */

const HOUR_MS = 60 * 60 * 1000

/** Starts of the last `days` local days, today last. */
export function lastDays(days: number, now = new Date()) {
  return Array.from(
    { length: days },
    (_, index) => new Date(now.getFullYear(), now.getMonth(), now.getDate() - days + 1 + index),
  )
}

/** Starts of the last `hours` local hours, the current one last. */
export function lastHours(hours: number, now = new Date()) {
  const current = new Date(now)
  current.setMinutes(0, 0, 0)
  return Array.from(
    { length: hours },
    (_, index) => new Date(current.getTime() - (hours - 1 - index) * HOUR_MS),
  )
}

/** How many of `dates` fall in each period. */
export function countByPeriod(dates: string[], starts: Date[]) {
  const times = dates.map((date) => Date.parse(date))
  return starts.map((start, index) => {
    const end = starts[index + 1]?.getTime() ?? Infinity
    return {
      day: start.toISOString(),
      count: times.filter((time) => time >= start.getTime() && time < end).length,
    }
  })
}

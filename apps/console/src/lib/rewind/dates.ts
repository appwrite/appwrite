export const DAY_MS = 86_400_000
export const REWIND_YEAR = 2026

export function dayOfYear(date: Date): number {
  return Math.min(
    364,
    Math.floor(
      (new Date(
        date.getFullYear(),
        date.getMonth(),
        date.getDate(),
        12,
      ).getTime() -
        new Date(date.getFullYear(), 0, 1).getTime()) /
        DAY_MS,
    ),
  )
}

export function addDays(date: Date, days: number): Date {
  const next = new Date(date)
  next.setDate(next.getDate() + days)
  return next
}

export interface RewindDates {
  /** March 10 */
  day: (date: Date) => string
  /** Mar 10 */
  short: (date: Date) => string
  /** March 10, 2026 */
  full: (date: Date) => string
  /** May 2023 */
  month: (date: Date) => string
  /** March */
  monthName: (date: Date) => string
  /** Aug 2025 */
  shortMonth: (date: Date, withYear: boolean) => string
}

export function createRewindDates(language: string): RewindDates {
  const format = (options: Intl.DateTimeFormatOptions) => {
    const formatter = new Intl.DateTimeFormat(language, options)
    return (date: Date) => formatter.format(date)
  }
  const shortMonth = format({ month: 'short' })
  const shortMonthYear = format({ month: 'short', year: 'numeric' })
  return {
    day: format({ month: 'long', day: 'numeric' }),
    short: format({ month: 'short', day: 'numeric' }),
    full: format({ month: 'long', day: 'numeric', year: 'numeric' }),
    month: format({ month: 'long', year: 'numeric' }),
    monthName: format({ month: 'long' }),
    shortMonth: (date, withYear) =>
      withYear ? shortMonthYear(date) : shortMonth(date),
  }
}

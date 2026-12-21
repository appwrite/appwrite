import { parseDateOnly, resolveInitDayUnlockDate } from './dates'
import {
  formatInitScheduleEventZoneTime,
  INIT_SCHEDULE_LIVE_DURATION_MS,
  parseInitScheduleTime,
} from './schedule-time'
import {
  isInitDayHidden,
  resolveInitCurrentDay,
  resolveInitRecapMode,
} from './event-visibility'
import {
  formatLaunchEventDayName,
  isLaunchEventDayLocked,
  type LaunchEventDayView,
} from './types'
import type { LaunchEvent, LaunchEventScheduleItem } from './types'

const INIT_PAGE_PATH = '/init'

function resolveInitPageUrl(origin?: string): string {
  if (origin) {
    return `${origin.replace(/\/+$/, '')}${INIT_PAGE_PATH}`
  }
  if (typeof window !== 'undefined') {
    return `${window.location.origin}${INIT_PAGE_PATH}`
  }
  return INIT_PAGE_PATH
}

function initPageAnchor(dayNumber: number): string {
  return `${INIT_PAGE_PATH}#day-${dayNumber}`
}

/** Schedule-only days (e.g. the community recap) have no day card to link to. */
function initScheduleItemAnchor(
  event: LaunchEvent<LaunchEventDayView>,
  item: LaunchEventScheduleItem,
): string {
  const hasDayCard = event.days.some((entry) => entry.day === item.day)
  return hasDayCard ? initPageAnchor(item.day) : INIT_PAGE_PATH
}

export type InitCalendarVisibilityOptions = {
  currentDay?: number
}

function getInitCalendarCurrentDay(
  event: LaunchEvent<LaunchEventDayView>,
  options?: InitCalendarVisibilityOptions,
): number {
  return resolveInitCurrentDay(event, options?.currentDay)
}

function isInitCalendarDayLocked(
  event: LaunchEvent<LaunchEventDayView>,
  dayNumber: number,
  options?: InitCalendarVisibilityOptions,
): boolean {
  if (resolveInitRecapMode(event, options?.currentDay)) {
    return false
  }

  const currentDay = getInitCalendarCurrentDay(event, options)
  return currentDay <= 0 || dayNumber > currentDay
}

/** The day as the page shows it: a surprise day is left out until its eve. */
function findInitCalendarDay(
  event: LaunchEvent<LaunchEventDayView>,
  dayNumber: number,
  options?: InitCalendarVisibilityOptions,
) {
  const day = event.days.find((entry) => entry.day === dayNumber)
  if (!day || resolveInitRecapMode(event, options?.currentDay)) return day
  return isInitDayHidden(day, getInitCalendarCurrentDay(event, options))
    ? undefined
    : day
}

function getInitCalendarDaySummary(
  event: LaunchEvent<LaunchEventDayView>,
  dayNumber: number,
  options?: InitCalendarVisibilityOptions,
): string {
  const day = findInitCalendarDay(event, dayNumber, options)
  if (!day) return ''

  if (
    isLaunchEventDayLocked(day) ||
    isInitCalendarDayLocked(event, dayNumber, options)
  ) {
    return `Init · ${formatLaunchEventDayName(day)} (${day.dateLabel})`
  }

  return `Init ${formatLaunchEventDayName(day)}: ${day.title}`
}

function getInitCalendarDayDescription(
  event: LaunchEvent<LaunchEventDayView>,
  dayNumber: number,
  options?: InitCalendarVisibilityOptions,
): string {
  const day = findInitCalendarDay(event, dayNumber, options)
  if (!day) return ''

  if (
    isLaunchEventDayLocked(day) ||
    isInitCalendarDayLocked(event, dayNumber, options)
  ) {
    return [
      'Coming soon.',
      '',
      `This launch unlocks on ${day.dateLabel}. Check back on Init for announcements, resources, and sessions.`,
      '',
      INIT_PAGE_PATH,
    ].join('\n')
  }

  return [
    day.description,
    '',
    `View on Init: ${initPageAnchor(dayNumber)}`,
  ].join('\n')
}

export function getInitCalendarDayMenuLabel(
  event: LaunchEvent<LaunchEventDayView>,
  dayNumber: number,
  options?: InitCalendarVisibilityOptions,
): string {
  const day = findInitCalendarDay(event, dayNumber, options)
  if (!day) return ''

  if (
    isLaunchEventDayLocked(day) ||
    isInitCalendarDayLocked(event, dayNumber, options)
  ) {
    return `${formatLaunchEventDayName(day)} · ${day.dateLabel}`
  }

  return `${formatLaunchEventDayName(day)} · ${day.title}`
}

function formatIcsDateOnly(date: Date): string {
  const year = date.getFullYear()
  const month = String(date.getMonth() + 1).padStart(2, '0')
  const day = String(date.getDate()).padStart(2, '0')
  return `${year}${month}${day}`
}

function formatIcsUtcTimestamp(date: Date): string {
  return date.toISOString().replace(/[-:]/g, '').replace(/\.\d{3}Z$/, 'Z')
}

function escapeIcsText(value: string): string {
  return value
    .replace(/\\/g, '\\\\')
    .replace(/;/g, '\\;')
    .replace(/,/g, '\\,')
    .replace(/\r?\n/g, '\\n')
}

function foldIcsLine(line: string): string {
  if (line.length <= 75) return line

  const chunks: string[] = [line.slice(0, 75)]
  let index = 75
  while (index < line.length) {
    chunks.push(` ${line.slice(index, index + 74)}`)
    index += 74
  }
  return chunks.join('\r\n')
}

function buildInitDayCalendarEvent(
  event: LaunchEvent<LaunchEventDayView>,
  dayNumber: number,
  options?: InitCalendarVisibilityOptions,
): string {
  const day = findInitCalendarDay(event, dayNumber, options)
  if (!day) return ''

  const unlockDate = resolveInitDayUnlockDate(event.startDate, dayNumber)
  const endDate = new Date(unlockDate)
  endDate.setDate(endDate.getDate() + 1)

  const summary = getInitCalendarDaySummary(event, dayNumber, options)
  const description = getInitCalendarDayDescription(event, dayNumber, options)

  const lines = [
    'BEGIN:VEVENT',
    `UID:init-${event.id}-day-${dayNumber}@appwrite.io`,
    `DTSTAMP:${formatIcsUtcTimestamp(new Date())}`,
    `DTSTART;VALUE=DATE:${formatIcsDateOnly(unlockDate)}`,
    `DTEND;VALUE=DATE:${formatIcsDateOnly(endDate)}`,
    foldIcsLine(`SUMMARY:${escapeIcsText(summary)}`),
    foldIcsLine(`DESCRIPTION:${escapeIcsText(description)}`),
    `URL:${resolveInitPageUrl()}#day-${dayNumber}`,
    'END:VEVENT',
  ]

  return lines.join('\r\n')
}

/** Build an ICS file containing all launch days for the event. */
export function buildInitEventCalendarIcs(
  event: LaunchEvent<LaunchEventDayView>,
  options?: InitCalendarVisibilityOptions,
): string {
  const dayNumbers = event.days
    .filter((day) => findInitCalendarDay(event, day.day, options))
    .map((day) => day.day)
    .sort((a, b) => a - b)
  const events = dayNumbers
    .map((dayNumber) => buildInitDayCalendarEvent(event, dayNumber, options))
    .filter(Boolean)
    .join('\r\n')

  const calendarName = `Init ${event.dateRangeLabel}`

  return [
    'BEGIN:VCALENDAR',
    'VERSION:2.0',
    'PRODID:-//Appwrite//Init//EN',
    'CALSCALE:GREGORIAN',
    'METHOD:PUBLISH',
    foldIcsLine(`X-WR-CALNAME:${escapeIcsText(calendarName)}`),
    events,
    'END:VCALENDAR',
  ].join('\r\n')
}

export function getInitEventCalendarFeedPath(eventSlug: string): string {
  return `/init/calendar/${eventSlug}`
}

export function getInitEventCalendarFeedUrl(
  eventSlug: string,
  origin?: string,
): string {
  const baseOrigin =
    origin ??
    (typeof window !== 'undefined'
      ? window.location.origin
      : 'https://cloud.appwrite.io')
  return `${baseOrigin}${getInitEventCalendarFeedPath(eventSlug)}`
}

export function getInitEventCalendarDownloadUrl(
  eventSlug: string,
  origin?: string,
): string {
  const url = new URL(getInitEventCalendarFeedUrl(eventSlug, origin))
  url.searchParams.set('download', '1')
  return url.toString()
}

function formatGoogleCalendarDate(date: Date): string {
  return formatIcsDateOnly(date)
}

/** UTC timestamp form, so calendar clients resolve the viewer's own zone. */
function formatCalendarUtcDateTime(date: Date): string {
  return formatIcsUtcTimestamp(date)
}

function getInitScheduleItemDateRange(
  event: LaunchEvent<LaunchEventDayView>,
  item: LaunchEventScheduleItem,
): { start: Date; end: Date; allDay: boolean } {
  const start = parseInitScheduleTime(item.startsAt)

  if (!start) {
    const fallbackStart = resolveInitDayUnlockDate(event.startDate, item.day)
    const fallbackEnd = new Date(fallbackStart)
    fallbackEnd.setDate(fallbackEnd.getDate() + 1)
    return { start: fallbackStart, end: fallbackEnd, allDay: true }
  }

  return {
    start,
    end: new Date(start.getTime() + INIT_SCHEDULE_LIVE_DURATION_MS),
    allDay: false,
  }
}

function getInitScheduleItemPlatformLabel(
  platform: LaunchEventScheduleItem['platform'],
): string {
  switch (platform) {
    case 'discord':
      return 'Discord'
    case 'reddit':
      return 'Reddit'
    case 'youtube':
      return 'YouTube'
  }
}

function getInitScheduleItemSummary(item: LaunchEventScheduleItem): string {
  return `Init: ${item.title}`
}

function getInitScheduleItemDescription(
  event: LaunchEvent<LaunchEventDayView>,
  item: LaunchEventScheduleItem,
): string {
  const details = [
    `${getInitScheduleItemPlatformLabel(item.platform)} · ${formatInitScheduleEventZoneTime(item.startsAt)}`,
    '',
    `View on Init: ${initScheduleItemAnchor(event, item)}`,
  ]

  if (item.href) {
    details.push('', item.href)
  }

  const day = event.days.find((entry) => entry.day === item.day)
  if (day && 'title' in day) {
    details.unshift(`${formatLaunchEventDayName(day)}: ${day.title}`, '')
  }

  return details.join('\n')
}

function buildInitScheduleItemCalendarEvent(
  event: LaunchEvent<LaunchEventDayView>,
  item: LaunchEventScheduleItem,
): string {
  const { start, end, allDay } = getInitScheduleItemDateRange(event, item)
  const dateLines = allDay
    ? [
        `DTSTART;VALUE=DATE:${formatIcsDateOnly(start)}`,
        `DTEND;VALUE=DATE:${formatIcsDateOnly(end)}`,
      ]
    : [
        `DTSTART:${formatCalendarUtcDateTime(start)}`,
        `DTEND:${formatCalendarUtcDateTime(end)}`,
      ]

  return [
    'BEGIN:VEVENT',
    `UID:init-${event.id}-${item.id}@appwrite.io`,
    `DTSTAMP:${formatIcsUtcTimestamp(new Date())}`,
    ...dateLines,
    foldIcsLine(`SUMMARY:${escapeIcsText(getInitScheduleItemSummary(item))}`),
    foldIcsLine(
      `DESCRIPTION:${escapeIcsText(getInitScheduleItemDescription(event, item))}`,
    ),
    `URL:${resolveInitPageUrl()}${initScheduleItemAnchor(event, item).slice(INIT_PAGE_PATH.length)}`,
    'END:VEVENT',
  ].join('\r\n')
}

export function buildInitScheduleItemCalendarIcs(
  event: LaunchEvent<LaunchEventDayView>,
  item: LaunchEventScheduleItem,
): string {
  return [
    'BEGIN:VCALENDAR',
    'VERSION:2.0',
    'PRODID:-//Appwrite//Init//EN',
    'CALSCALE:GREGORIAN',
    'METHOD:PUBLISH',
    foldIcsLine(`X-WR-CALNAME:${escapeIcsText(getInitScheduleItemSummary(item))}`),
    buildInitScheduleItemCalendarEvent(event, item),
    'END:VCALENDAR',
  ].join('\r\n')
}

export function buildGoogleCalendarScheduleItemEventUrl(
  event: LaunchEvent<LaunchEventDayView>,
  item: LaunchEventScheduleItem,
): string {
  const { start, end, allDay } = getInitScheduleItemDateRange(event, item)
  const dates = allDay
    ? `${formatGoogleCalendarDate(start)}/${formatGoogleCalendarDate(end)}`
    : `${formatCalendarUtcDateTime(start)}/${formatCalendarUtcDateTime(end)}`

  const params = new URLSearchParams({
    action: 'TEMPLATE',
    text: getInitScheduleItemSummary(item),
    dates,
    details: getInitScheduleItemDescription(event, item),
    location: item.href ?? resolveInitPageUrl(),
  })

  return `https://calendar.google.com/calendar/render?${params.toString()}`
}

function buildInitCalendarWeekDetails(
  event: LaunchEvent<LaunchEventDayView>,
  options?: InitCalendarVisibilityOptions,
): string {
  const dayLines = event.days
    .filter((day) => findInitCalendarDay(event, day.day, options))
    .sort((a, b) => a.day - b.day)
    .map((day) => {
      const name = formatLaunchEventDayName(day)
      if (
        isLaunchEventDayLocked(day) ||
        isInitCalendarDayLocked(event, day.day, options)
      ) {
        return `${name} (${day.dateLabel}): Coming soon`
      }

      return `${name} (${day.dateLabel}): ${day.title}`
    })

  return [
    event.description,
    '',
    'Daily launches:',
    ...dayLines,
    '',
    INIT_PAGE_PATH,
  ].join('\n')
}

/** Full Init week as one all-day event (reliable Google Calendar deep link). */
export function buildGoogleCalendarWeekEventUrl(
  event: LaunchEvent<LaunchEventDayView>,
  options?: InitCalendarVisibilityOptions,
): string {
  const start = parseDateOnly(event.startDate)
  const end = parseDateOnly(event.endDate)
  end.setDate(end.getDate() + 1)

  const params = new URLSearchParams({
    action: 'TEMPLATE',
    text: `Init ${event.dateRangeLabel}`,
    dates: `${formatGoogleCalendarDate(start)}/${formatGoogleCalendarDate(end)}`,
    details: buildInitCalendarWeekDetails(event, options),
    location: resolveInitPageUrl(),
  })

  return `https://calendar.google.com/calendar/render?${params.toString()}`
}

/** Single launch day as an all-day Google Calendar event. */
export function buildGoogleCalendarDayEventUrl(
  event: LaunchEvent<LaunchEventDayView>,
  dayNumber: number,
  options?: InitCalendarVisibilityOptions,
): string {
  const day = findInitCalendarDay(event, dayNumber, options)
  if (!day) return ''

  const unlockDate = resolveInitDayUnlockDate(event.startDate, dayNumber)
  const endDate = new Date(unlockDate)
  endDate.setDate(endDate.getDate() + 1)

  const params = new URLSearchParams({
    action: 'TEMPLATE',
    text: getInitCalendarDaySummary(event, dayNumber, options),
    dates: `${formatGoogleCalendarDate(unlockDate)}/${formatGoogleCalendarDate(endDate)}`,
    details: getInitCalendarDayDescription(event, dayNumber, options),
    location: resolveInitPageUrl(),
  })

  return `https://calendar.google.com/calendar/render?${params.toString()}`
}

export function openGoogleCalendarEventUrl(url: string): void {
  window.open(url, '_blank', 'noopener,noreferrer')
}

export function downloadInitEventCalendar(
  event: LaunchEvent<LaunchEventDayView>,
  options?: InitCalendarVisibilityOptions,
): void {
  const ics = buildInitEventCalendarIcs(event, options)
  const blob = new Blob([ics], { type: 'text/calendar;charset=utf-8' })
  const url = URL.createObjectURL(blob)
  const anchor = document.createElement('a')
  anchor.href = url
  anchor.download = `${event.slug}.ics`
  anchor.click()
  URL.revokeObjectURL(url)
}

export function downloadInitScheduleItemCalendar(
  event: LaunchEvent<LaunchEventDayView>,
  item: LaunchEventScheduleItem,
): void {
  const ics = buildInitScheduleItemCalendarIcs(event, item)
  const blob = new Blob([ics], { type: 'text/calendar;charset=utf-8' })
  const url = URL.createObjectURL(blob)
  const anchor = document.createElement('a')
  anchor.href = url
  anchor.download = `${event.slug}-${item.id}.ics`
  anchor.click()
  URL.revokeObjectURL(url)
}

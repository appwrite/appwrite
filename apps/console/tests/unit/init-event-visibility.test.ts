import { describe, expect, test } from 'bun:test'
import {
  resolveInitDayRevealDate,
  resolveInitDayUnlockDate,
} from '@/lib/init/dates'
import { applyInitEventVisibility } from '@/lib/init/event-visibility'
import { LAUNCH_EVENTS } from '@/lib/init/events'
import { resolveInitBrowseDisplayCurrentDay } from '@/lib/init/init-event-browse'
import { buildInitEventCalendarIcs } from '@/lib/init/init-calendar'
import {
  formatInitMockCurrentDay,
  getInitEventDayCount,
  getInitMockCurrentDayDefault,
  isValidInitMockCurrentDay,
} from '@/lib/init/mock-current-day'
import { getLaunchWeekLastDay, isLaunchEventDayLocked } from '@/lib/init/types'
import {
  formatInitScheduleTime,
  INIT_EVENT_TIME_ZONE,
} from '@/lib/init/schedule-time'

const event = LAUNCH_EVENTS[0]!

const BEFORE_KEYNOTE = Date.parse('2026-08-31T07:00:00-07:00')
const KEYNOTE_STARTING_SOON = Date.parse('2026-08-31T08:30:00-07:00')
const DURING_KEYNOTE = Date.parse('2026-08-31T09:30:00-07:00')
const AFTER_KEYNOTE = Date.parse('2026-08-31T10:30:00-07:00')

function scheduleItem(currentDay: number, id: string, nowMs: number) {
  return applyInitEventVisibility(event, { currentDay, nowMs }).schedule.find(
    (item) => item.id === id,
  )
}

describe('init schedule live state', () => {
  test('does not mark the day 1 stream live before the event starts', () => {
    const keynote = scheduleItem(0, 'sched-keynote', DURING_KEYNOTE)
    expect(keynote?.isLive).toBe(false)
    expect(keynote?.isStartingSoon).toBe(false)
    expect(
      formatInitScheduleTime(keynote!.startsAt, {
        language: 'en',
        timeZone: INIT_EVENT_TIME_ZONE,
      }),
    ).toBe('9:00 AM')
  })

  test('marks the day 1 stream live only on day 1 during its window', () => {
    expect(scheduleItem(1, 'sched-keynote', DURING_KEYNOTE)?.isLive).toBe(true)
    expect(scheduleItem(3, 'sched-keynote', DURING_KEYNOTE)?.isLive).toBe(false)
  })

  test('follows the clock around the day 1 stream window', () => {
    expect(scheduleItem(1, 'sched-keynote', BEFORE_KEYNOTE)?.isLive).toBe(false)
    expect(
      scheduleItem(1, 'sched-keynote', BEFORE_KEYNOTE)?.isStartingSoon,
    ).toBe(false)

    const startingSoon = scheduleItem(1, 'sched-keynote', KEYNOTE_STARTING_SOON)
    expect(startingSoon?.isLive).toBe(false)
    expect(startingSoon?.isStartingSoon).toBe(true)

    const ended = scheduleItem(1, 'sched-keynote', AFTER_KEYNOTE)
    expect(ended?.isLive).toBe(false)
    expect(ended?.isStartingSoon).toBe(false)
  })
})

describe('init schedule titles', () => {
  const init5 = LAUNCH_EVENTS.find((entry) => entry.id === 'init-nov-2026')!
  const titleOf = (currentDay: number, id: string) =>
    applyInitEventVisibility(init5, { currentDay, nowMs: 0 }).schedule.find(
      (item) => item.id === id,
    )?.title

  test('masks a launch session until its day unlocks', () => {
    expect(titleOf(1, 'sched-nov5-videos')).toBe('Launch event')
    expect(titleOf(2, 'sched-nov5-videos')).toBe('Appwrite Videos launch event')
  })

  test('keeps the titles of sessions after the launch week', () => {
    expect(titleOf(0, 'sched-nov5-ama')).toBe('Init 5 AMA')
    expect(titleOf(3, 'sched-nov5-ama')).toBe('Init 5 AMA')
  })

  test('keeps the AMA title on the One more thing day', () => {
    expect(titleOf(5, 'sched-nov5-ama')).toBe('Init 5 AMA')
    expect(titleOf(6, 'sched-nov5-ama')).toBe('Init 5 AMA')
  })
})

describe('init default day', () => {
  const init5 = LAUNCH_EVENTS.find((entry) => entry.id === 'init-nov-2026')!
  const init4 = LAUNCH_EVENTS.find((entry) => entry.id === 'init-july-2026')!
  const DURING_INIT_5 = new Date('2026-11-30T12:00:00Z')

  test('reveals Init 5 days 1 to 5 with One more thing locked', () => {
    const display = applyInitEventVisibility(init5)
    expect(display.isRecapMode).toBe(false)
    expect(display.currentDay).toBe(5)
    expect(display.days.map((day) => 'isLocked' in day)).toEqual([
      false,
      false,
      false,
      false,
      false,
      true,
    ])
  })

  test('shows Init 5 on the default day, not a day from its dates', () => {
    const currentDay = resolveInitBrowseDisplayCurrentDay(
      init5,
      getInitMockCurrentDayDefault(),
      new Date('2026-12-05T12:00:00Z'),
    )
    expect(currentDay).toBe(5)
  })

  test('opens a past Init week as a recap from the default day', () => {
    const currentDay = resolveInitBrowseDisplayCurrentDay(
      init4,
      getInitMockCurrentDayDefault(),
      DURING_INIT_5,
    )
    expect(applyInitEventVisibility(init4, { currentDay }).isRecapMode).toBe(
      true,
    )
  })
})

describe('init day reveal time', () => {
  const init5 = LAUNCH_EVENTS.find((entry) => entry.id === 'init-nov-2026')!

  test("counts down to each day's launch event, not midnight", () => {
    const days = [1, 2, 3, 4, 5].map((day) =>
      resolveInitDayRevealDate(init5, day).toISOString(),
    )
    expect(days).toEqual([
      '2026-11-30T16:00:00.000Z',
      '2026-12-01T16:00:00.000Z',
      '2026-12-02T16:00:00.000Z',
      '2026-12-03T16:00:00.000Z',
      '2026-12-04T16:00:00.000Z',
    ])
  })

  test('falls back to local midnight for a day without sessions', () => {
    const noSessions = { startDate: init5.startDate, schedule: [] }
    expect(resolveInitDayRevealDate(noSessions, 2).getTime()).toBe(
      resolveInitDayUnlockDate(init5.startDate, 2).getTime(),
    )
  })
})

describe('Init 5 One more thing', () => {
  const init5 = LAUNCH_EVENTS.find((entry) => entry.id === 'init-nov-2026')!
  const daysOn = (currentDay: number) =>
    applyInitEventVisibility(init5, { currentDay }).days
  const oneMoreThing = (currentDay: number) =>
    daysOn(currentDay).find((day) => day.day === 6)

  test('stays off the page before day 5', () => {
    for (const currentDay of [0, 1, 4]) {
      expect(daysOn(currentDay).map((day) => day.day)).toEqual([1, 2, 3, 4, 5])
    }
  })

  test('shows locked on day 5, with its name and nothing else', () => {
    const day = oneMoreThing(5)!
    expect(isLaunchEventDayLocked(day)).toBe(true)
    expect(day.label).toBe('One more thing')
    expect('title' in day).toBe(false)
  })

  test('unlocks on its own day', () => {
    const day = oneMoreThing(6)!
    expect(isLaunchEventDayLocked(day)).toBe(false)
    expect('title' in day && day.title).toBe("What's next for TablesDB")
    expect('isLive' in day && day.isLive).toBe(true)
  })

  test('the recap starts the day after it, with all six days', () => {
    expect(applyInitEventVisibility(init5, { currentDay: 6 }).isRecapMode).toBe(
      false,
    )
    const recap = applyInitEventVisibility(init5, { currentDay: 7 })
    expect(recap.isRecapMode).toBe(true)
    expect(recap.days.map((day) => day.day)).toEqual([1, 2, 3, 4, 5, 6])
  })

  test('the launch week still ends on day 5', () => {
    expect(getLaunchWeekLastDay(init5.days)).toBe(5)
  })
})

describe('Init calendar with One more thing', () => {
  const init5 = LAUNCH_EVENTS.find((entry) => entry.id === 'init-nov-2026')!

  test('leaves the surprise out of the feed before day 5', () => {
    const ics = buildInitEventCalendarIcs(init5, { currentDay: 4 })
    expect(ics).not.toContain('day-6@')
    expect(ics).not.toContain('One more thing')
  })

  test('lists it locked from day 5, without its title', () => {
    const ics = buildInitEventCalendarIcs(init5, { currentDay: 5 })
    expect(ics).toContain('day-6@')
    expect(ics).toContain('One more thing')
    expect(ics).not.toContain('TablesDB')
  })
})

describe('Init debug day', () => {
  const init4 = LAUNCH_EVENTS.find((entry) => entry.id === 'init-july-2026')!
  const init5 = LAUNCH_EVENTS.find((entry) => entry.id === 'init-nov-2026')!

  test('Init 5 has a sixth day, named rather than numbered', () => {
    expect(getInitEventDayCount(init5)).toBe(6)
    expect(formatInitMockCurrentDay(3, init5)).toBe('Day 3 of 5')
    expect(formatInitMockCurrentDay(6, init5)).toBe(
      'One more thing, after day 5',
    )
    expect(formatInitMockCurrentDay(7, init5)).toContain('Recap mode')
    expect(formatInitMockCurrentDay(8, init5)).toContain('banner hidden')
  })

  test('Init 4 keeps its five days', () => {
    expect(getInitEventDayCount(init4)).toBe(5)
    expect(formatInitMockCurrentDay(6, init4)).toContain('Recap mode')
  })

  test("stored days up to Init 5's banner-off stop are valid", () => {
    expect(isValidInitMockCurrentDay(8)).toBe(true)
    expect(isValidInitMockCurrentDay(9)).toBe(false)
  })
})

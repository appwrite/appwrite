import { describe, expect, test } from 'bun:test'
import {
  resolveInitDayRevealDate,
  resolveInitDayUnlockDate,
} from '@/lib/init/dates'
import { applyInitEventVisibility } from '@/lib/init/event-visibility'
import { LAUNCH_EVENTS } from '@/lib/init/events'
import { resolveInitBrowseDisplayCurrentDay } from '@/lib/init/init-event-browse'
import { getInitMockCurrentDayDefault } from '@/lib/init/mock-current-day'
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
    expect(titleOf(2, 'sched-nov5-videos')).toBe(
      'Appwrite Videos launch event',
    )
  })

  test('keeps the titles of sessions after the launch week', () => {
    expect(titleOf(0, 'sched-nov5-ama')).toBe('Init 5 AMA')
    expect(titleOf(3, 'sched-nov5-ama')).toBe('Init 5 AMA')
  })
})

describe('init default day', () => {
  const init5 = LAUNCH_EVENTS.find((entry) => entry.id === 'init-nov-2026')!
  const init4 = LAUNCH_EVENTS.find((entry) => entry.id === 'init-july-2026')!
  const DURING_INIT_5 = new Date('2026-11-30T12:00:00Z')

  test('reveals Init 5 days 1 and 2 with later days locked', () => {
    const display = applyInitEventVisibility(init5)
    expect(display.isRecapMode).toBe(false)
    expect(display.currentDay).toBe(2)
    expect(display.days.map((day) => 'isLocked' in day)).toEqual([
      false,
      false,
      true,
      true,
      true,
    ])
  })

  test('shows Init 5 on the default day, not a day from its dates', () => {
    const currentDay = resolveInitBrowseDisplayCurrentDay(
      init5,
      getInitMockCurrentDayDefault(),
      new Date('2026-12-03T12:00:00Z'),
    )
    expect(currentDay).toBe(2)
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

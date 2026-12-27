import { describe, expect, test } from 'bun:test'
import { countByPeriod, lastDays, lastHours } from '@/lib/admin/periods'

const NOW = new Date(2026, 11, 25, 10, 42, 7)

describe('lastDays', () => {
  test('starts each day at local midnight, today last', () => {
    const days = lastDays(30, NOW)
    expect(days).toHaveLength(30)
    expect(days[0]).toEqual(new Date(2026, 10, 26))
    expect(days.at(-1)).toEqual(new Date(2026, 11, 25))
  })
})

describe('lastHours', () => {
  test('starts each hour on the hour, the current one last', () => {
    const hours = lastHours(24, NOW)
    expect(hours).toHaveLength(24)
    expect(hours[0]).toEqual(new Date(2026, 11, 24, 11))
    expect(hours.at(-1)).toEqual(new Date(2026, 11, 25, 10))
  })
})

describe('countByPeriod', () => {
  test('counts a date in the period it falls in, zero where none do', () => {
    const at = (...time: [number, number, number, number?, number?]) => new Date(...time).toISOString()
    const counts = countByPeriod(
      [
        at(2026, 11, 22, 23, 59), // before the first day
        at(2026, 11, 23), // on a boundary
        at(2026, 11, 23, 23, 59),
        at(2026, 11, 25, 10, 41),
      ],
      lastDays(3, NOW),
    )
    expect(counts).toEqual([
      { day: at(2026, 11, 23), count: 2 },
      { day: at(2026, 11, 24), count: 0 },
      { day: at(2026, 11, 25), count: 1 },
    ])
  })
})

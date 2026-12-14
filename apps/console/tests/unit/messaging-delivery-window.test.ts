import { describe, expect, test } from 'bun:test'
import { MessageStatus } from '@appwrite.io/console'
import {
  MESSAGE_DELIVERY_CHART_BUCKETS,
  getMessageDeliveryTotalsRange,
  getMessageDeliveryWindow,
} from '@/lib/usage/messaging-usage'

const MINUTE = 60_000
const deliveredAt = '2026-12-01T14:32:40.000Z'
const delivered = Date.parse(deliveredAt)

describe('message delivery chart window', () => {
  test('a sent message ends a few minutes after it finished, on whole buckets', () => {
    const window = getMessageDeliveryWindow(
      { status: MessageStatus.Sent, deliveredAt },
      '1m',
      delivered + 3 * 24 * 60 * MINUTE,
    )

    expect(window).not.toBeNull()
    expect(window!.interval).toBe('1m')
    // 14:32 is the last bucket with deliveries; four empty ones follow.
    expect(window!.to.toISOString()).toBe('2026-12-01T14:36:59.999Z')
    expect(window!.from.toISOString()).toBe('2026-12-01T14:07:00.000Z')
    expect((window!.to.getTime() + 1 - window!.from.getTime()) / MINUTE).toBe(
      MESSAGE_DELIVERY_CHART_BUCKETS,
    )
  })

  test('the send itself falls inside the window', () => {
    const window = getMessageDeliveryWindow(
      { status: MessageStatus.Failed, deliveredAt },
      '1m',
      delivered,
    )!

    expect(window.from.getTime()).toBeLessThan(delivered)
    expect(window.to.getTime()).toBeGreaterThan(delivered)
  })

  test('a coarser plan interval keeps thirty buckets of that size', () => {
    const window = getMessageDeliveryWindow(
      { status: MessageStatus.Sent, deliveredAt },
      '1h',
      delivered,
    )!

    expect(window.interval).toBe('1h')
    expect(
      (window.to.getTime() + 1 - window.from.getTime()) / (60 * MINUTE),
    ).toBe(MESSAGE_DELIVERY_CHART_BUCKETS)
  })

  test('a message still sending is charted around now', () => {
    const now = Date.parse('2026-12-01T09:10:30.000Z')
    const window = getMessageDeliveryWindow(
      { status: MessageStatus.Processing, deliveredAt: null },
      '1m',
      now,
    )!

    expect(window.from.getTime()).toBeLessThan(now)
    expect(window.to.getTime()).toBeGreaterThan(now)
  })

  test('a draft or a scheduled message has nothing to chart', () => {
    expect(
      getMessageDeliveryWindow(
        { status: MessageStatus.Draft, deliveredAt: null },
        '1m',
        0,
      ),
    ).toBeNull()
    expect(
      getMessageDeliveryWindow(
        { status: MessageStatus.Scheduled, deliveredAt: null },
        '1m',
        0,
      ),
    ).toBeNull()
  })
})

describe('message delivery totals range', () => {
  test('runs from creation to an hour after the send', () => {
    const range = getMessageDeliveryTotalsRange(
      { $createdAt: '2026-11-28T10:00:00.000Z', deliveredAt },
      delivered + 24 * 60 * MINUTE,
    )

    expect(range.from.toISOString()).toBe('2026-11-28T09:59:00.000Z')
    expect(range.to.getTime()).toBe(delivered + 60 * MINUTE)
  })

  test('never runs past now', () => {
    const now = delivered + 5 * MINUTE
    const range = getMessageDeliveryTotalsRange(
      { $createdAt: '2026-12-01T14:00:00.000Z', deliveredAt },
      now,
    )

    expect(range.to.getTime()).toBe(now)
  })

  test('a message still sending counts up to now', () => {
    const now = Date.parse('2026-12-01T09:10:30.000Z')
    const range = getMessageDeliveryTotalsRange(
      { $createdAt: '2026-12-01T09:00:00.000Z', deliveredAt: null },
      now,
    )

    expect(range.to.getTime()).toBe(now)
  })
})

import { describe, expect, test } from 'bun:test'
import { MessageStatus } from '@appwrite.io/console'
import { groupUsageTotalsByResource } from '@/lib/usage/usage-events-common'
import {
  getPushDeliveriesStart,
  getPushProviderRows,
  hasPushDeliveries,
} from '@/lib/usage/messaging-usage'

const NOW = Date.parse('2026-12-09T12:00:00.000Z')

describe('groupUsageTotalsByResource', () => {
  test('splits each metric by message and sums repeated rows', () => {
    const totals = groupUsageTotalsByResource(
      new Map([
        [
          'messages.push.fcm.sent',
          [
            { resourceId: 'a', value: 120 },
            { resourceId: 'a', value: 2 },
            { resourceId: 'b', value: 5 },
          ],
        ],
        ['messages.push.apns.failed', [{ resourceId: 'b', value: 3 }]],
        ['messages.push.apns.sent', [{ resourceId: '', value: 9 }]],
      ]),
    )

    expect(totals.get('a')).toEqual(new Map([['messages.push.fcm.sent', 122]]))
    expect(totals.get('b')).toEqual(
      new Map([
        ['messages.push.fcm.sent', 5],
        ['messages.push.apns.failed', 3],
      ]),
    )
    // A row without a resource belongs to no message.
    expect(totals.size).toBe(2)
  })
})

describe('getPushProviderRows', () => {
  test('lists the push providers each message went through, busiest first', () => {
    const rows = getPushProviderRows(
      new Map([
        [
          'a',
          new Map([
            ['messages.push.fcm.sent', 122],
            ['messages.push.apns.sent', 94],
            ['messages.push.apns.failed', 3],
            // Not a push provider, so not on a push message's card.
            ['messages.email.sendgrid.sent', 7],
          ]),
        ],
      ]),
      ['a', 'b'],
    )

    expect(
      rows.get('a')?.map(({ provider, label, sent, failed }) => ({
        provider,
        label,
        sent,
        failed,
      })),
    ).toEqual([
      {
        provider: 'fcm',
        label: 'Firebase Cloud Messaging',
        sent: 122,
        failed: 0,
      },
      {
        provider: 'apns',
        label: 'Apple Push Notifications',
        sent: 94,
        failed: 3,
      },
    ])
    // Asked for but nothing recorded: an empty list, not a missing entry.
    expect(rows.get('b')).toEqual([])
  })
})

describe('hasPushDeliveries', () => {
  const sentAt = '2026-12-09T10:00:00.000Z'
  const push = {
    providerType: 'push',
    status: MessageStatus.Sent,
    $createdAt: sentAt,
    deliveredAt: sentAt,
  }
  const floor = new Date(NOW - 24 * 3_600_000)

  test('a sent or failed push inside retention', () => {
    expect(hasPushDeliveries(push, floor)).toBe(true)
    expect(
      hasPushDeliveries({ ...push, status: MessageStatus.Failed }, floor),
    ).toBe(true)
    expect(hasPushDeliveries(push, null)).toBe(true)
  })

  test('not other channels, unsent pushes or sends past retention', () => {
    expect(hasPushDeliveries({ ...push, providerType: 'email' }, floor)).toBe(
      false,
    )
    for (const status of [
      MessageStatus.Draft,
      MessageStatus.Scheduled,
      MessageStatus.Processing,
    ]) {
      expect(
        hasPushDeliveries({ ...push, status, deliveredAt: '' }, floor),
      ).toBe(false)
    }
    const old = '2026-12-01T10:00:00.000Z'
    expect(hasPushDeliveries({ ...push, deliveredAt: old }, floor)).toBe(false)
  })

  test('a push created long ago but scheduled and sent recently', () => {
    const scheduled = {
      ...push,
      $createdAt: '2026-10-01T09:00:00.000Z',
      scheduledAt: sentAt,
    }
    expect(hasPushDeliveries(scheduled, floor)).toBe(true)
  })
})

describe('getPushDeliveriesStart', () => {
  const floor = new Date(NOW - 30 * 24 * 3_600_000)
  const message = (
    $id: string,
    $createdAt: string,
    scheduledAt: string | null = null,
  ) => ({
    $id,
    $createdAt,
    scheduledAt,
    deliveredAt: scheduledAt ?? $createdAt,
  })

  test('a minute before the earliest send, which starts at the schedule', () => {
    expect(
      getPushDeliveriesStart(
        [
          message('a', '2026-12-09T08:00:00.000Z'),
          // Created two months ago, sent this morning.
          message('b', '2026-10-01T09:00:00.000Z', '2026-12-09T07:00:00.000Z'),
        ],
        floor,
      ).toISOString(),
    ).toBe('2026-12-09T06:59:00.000Z')
  })

  test('a schedule later than the send comes from creation instead', () => {
    // A draft kept a suggested time, then was sent right away.
    expect(
      getPushDeliveriesStart(
        [
          {
            $id: 'a',
            $createdAt: '2026-12-09T08:00:00.000Z',
            scheduledAt: '2026-12-10T09:00:00.000Z',
            deliveredAt: '2026-12-09T08:00:05.000Z',
          },
        ],
        floor,
      ).toISOString(),
    ).toBe('2026-12-09T07:59:00.000Z')
  })

  test('never before the retention floor', () => {
    expect(
      getPushDeliveriesStart(
        [message('a', '2026-10-01T09:00:00.000Z')],
        floor,
      ).getTime(),
    ).toBe(floor.getTime())
    expect(
      getPushDeliveriesStart(
        [message('a', '2026-10-01T09:00:00.000Z')],
        null,
      ).toISOString(),
    ).toBe('2026-10-01T08:59:00.000Z')
  })
})

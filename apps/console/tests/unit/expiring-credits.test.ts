import { describe, expect, it } from 'bun:test'
import {
  CREDITS_EXPIRY_ALERT_DAYS,
  creditsExpiryBannerId,
  summarizeExpiringCredits,
} from '@/lib/billing/expiring-credits'

const now = new Date(2026, 11, 2, 9, 0, 0)

function credit(credits: number, expiration: Date, status: string = 'active') {
  return { credits, expiration: expiration.toISOString(), status }
}

function daysFromNow(days: number, hour = 12): Date {
  return new Date(2026, 11, 2 + days, hour, 0, 0)
}

describe('summarizeExpiringCredits', () => {
  it('returns null without credits in the window', () => {
    expect(summarizeExpiringCredits([], now)).toBeNull()
    expect(
      summarizeExpiringCredits(
        [credit(10, daysFromNow(CREDITS_EXPIRY_ALERT_DAYS + 1))],
        now,
      ),
    ).toBeNull()
  })

  it('ignores expired, spent and disabled credits', () => {
    expect(
      summarizeExpiringCredits(
        [
          credit(10, new Date(now.getTime() - 1000)),
          credit(0, daysFromNow(5)),
          credit(10, daysFromNow(5), 'disabled'),
        ],
        now,
      ),
    ).toBeNull()
  })

  it('sums the soonest day only, so the amount is what that date loses', () => {
    const summary = summarizeExpiringCredits(
      [
        credit(4, daysFromNow(12)),
        credit(2, daysFromNow(5, 10)),
        credit(2, daysFromNow(5, 18)),
      ],
      now,
    )

    expect(summary?.amount).toBe(4)
    expect(summary?.daysLeft).toBe(5)
    expect(summary?.expiresAt.toISOString()).toBe(
      daysFromNow(5, 10).toISOString(),
    )
    expect(summary?.stage).toBe('early')
  })

  it('counts calendar days, so later today is today and early tomorrow is tomorrow', () => {
    expect(
      summarizeExpiringCredits([credit(2, daysFromNow(0, 23))], now)?.daysLeft,
    ).toBe(0)
    expect(
      summarizeExpiringCredits([credit(2, daysFromNow(1, 1))], now)?.daysLeft,
    ).toBe(1)
  })

  it('enters the final stage three days out', () => {
    expect(
      summarizeExpiringCredits([credit(2, daysFromNow(3))], now)?.stage,
    ).toBe('final')
    expect(
      summarizeExpiringCredits([credit(2, daysFromNow(4))], now)?.stage,
    ).toBe('early')
  })
})

describe('creditsExpiryBannerId', () => {
  it('changes with the batch and the stage', () => {
    const expiresAt = new Date('2026-12-20T10:00:00Z')
    const early = creditsExpiryBannerId('org1', { expiresAt, stage: 'early' })

    expect(early).toBe('credits-expiry-org1-2026-12-20-early')
    expect(
      creditsExpiryBannerId('org1', { expiresAt, stage: 'final' }),
    ).not.toBe(early)
    expect(
      creditsExpiryBannerId('org1', {
        expiresAt: new Date('2027-01-20T10:00:00Z'),
        stage: 'early',
      }),
    ).not.toBe(early)
  })
})

import { describe, expect, test } from 'bun:test'
import type { Models } from '@appwrite.io/console'
import { canRetryRule, canViewRuleLogs } from '@/lib/utils/proxy-domains'
import {
  getDomainStatusBadgeConfig,
  getLaggingRegions,
  getRuleStatusBadgeConfig,
  hasWrongDnsRecord,
} from '@/lib/utils/status-badge'

const ISSUED = 'SSL certificate successfully issued.'
const WARNING =
  'SSL certificate expires soon, and the certificate provider has not renewed it yet.'

const DAY_MS = 24 * 60 * 60 * 1000
const NOW = new Date('2026-11-03T12:00:00.000Z')

function expiresIn(ms: number): string {
  return new Date(NOW.getTime() + ms).toISOString()
}

function region(
  id: string,
  status: Models.ProxyRuleRecordRegion['status'],
): Models.ProxyRuleRecordRegion {
  return { id, name: id, status, current: [] }
}

describe('getRuleStatusBadgeConfig', () => {
  test('keeps Active when the server reports no certificate state', () => {
    expect(getRuleStatusBadgeConfig({ status: 'verified' }, NOW)).toEqual({
      variant: 'success',
      label: 'Active',
    })
    expect(
      getRuleStatusBadgeConfig(
        { status: 'verified', expireAt: '', certificateStatus: '' },
        NOW,
      ),
    ).toEqual({ variant: 'success', label: 'Active' })
    expect(
      getRuleStatusBadgeConfig(
        { status: 'verified', expireAt: 'not a date', certificateStatus: '' },
        NOW,
      ),
    ).toEqual({ variant: 'success', label: 'Active' })
  })

  test('keeps a plain Active badge for a healthy certificate, even close to expiry', () => {
    // Renewal is Appwrite's job: nothing to act on, so no warning and no date.
    for (const certificateStatus of [
      'issued',
      'renewing',
      'expiring',
      'unknown',
      '',
    ]) {
      for (const remaining of [20 * DAY_MS, DAY_MS]) {
        expect(
          getRuleStatusBadgeConfig(
            {
              status: 'verified',
              expireAt: expiresIn(remaining),
              certificateStatus,
            },
            NOW,
          ),
        ).toEqual({ variant: 'success', label: 'Active' })
      }
    }
  })

  test('shows an expired certificate as an error, over any other state', () => {
    for (const certificateStatus of ['failed', 'blocked', 'expiring', '']) {
      const config = getRuleStatusBadgeConfig(
        { status: 'verified', expireAt: expiresIn(-1), certificateStatus },
        NOW,
      )
      expect(config.variant).toBe('error')
      expect(config.label).toBe('Certificate expired')
      expect(config.hint).toBeDefined()
    }
  })

  test('shows a failed renewal with when the certificate expires', () => {
    const expireAt = expiresIn(DAY_MS)
    const config = getRuleStatusBadgeConfig(
      { status: 'verified', expireAt, certificateStatus: 'failed' },
      NOW,
    )
    expect(config).toMatchObject({ variant: 'error', label: 'Renewal failed' })
    expect(config.hint).toBeDefined()
    expect(config.expireAt?.toISOString()).toBe(expireAt)

    const unknownExpiry = getRuleStatusBadgeConfig(
      { status: 'verified', certificateStatus: 'failed' },
      NOW,
    )
    expect(unknownExpiry).toMatchObject({
      variant: 'error',
      label: 'Renewal failed',
    })
    expect(unknownExpiry.expireAt).toBeUndefined()
  })

  test('shows a blocked renewal with when the certificate expires', () => {
    const expireAt = expiresIn(20 * DAY_MS)
    const config = getRuleStatusBadgeConfig(
      { status: 'verified', expireAt, certificateStatus: 'blocked' },
      NOW,
    )
    expect(config).toMatchObject({
      variant: 'warning',
      label: 'Renewal blocked',
    })
    expect(config.hint).toBeDefined()
    expect(config.expireAt?.toISOString()).toBe(expireAt)
  })

  test('shows a certificate that failed on a DNS record as blocked', () => {
    const config = getRuleStatusBadgeConfig(
      { status: 'unverified', certificateStatus: 'blocked' },
      NOW,
    )
    expect(config).toMatchObject({
      variant: 'warning',
      label: 'Certificate blocked',
    })
    expect(config.hint).toBeDefined()
  })

  test('asks for the ownership TXT record of a contested rule, inside and past the check window', () => {
    const records = [
      { type: 'CNAME', status: 'verified', required: false },
      { type: 'TXT', status: 'missing', required: true },
    ]
    const waiting = getRuleStatusBadgeConfig(
      { status: 'created', $createdAt: expiresIn(-DAY_MS), records },
      NOW,
    )
    expect(waiting).toMatchObject({ variant: 'error', label: 'Action needed' })
    expect(waiting.hint).toContain('TXT record')
    expect(waiting.hint).not.toContain('verify again')
    const stopped = getRuleStatusBadgeConfig(
      { status: 'created', $createdAt: expiresIn(-4 * DAY_MS), records },
      NOW,
    )
    expect(stopped).toMatchObject({ variant: 'error', label: 'Action needed' })
    expect(stopped.hint).toContain('verify again')
  })

  test('keeps the plain DNS badge once the holder proved it owns the domain', () => {
    expect(
      getRuleStatusBadgeConfig(
        {
          status: 'created',
          $createdAt: expiresIn(-DAY_MS),
          records: [{ type: 'TXT', status: 'verified', required: false }],
        },
        NOW,
      ),
    ).toMatchObject({ variant: 'warning', label: 'Waiting for DNS' })
  })

  test('waits for DNS while Appwrite still checks a rule, and fails it once the checks stop', () => {
    // The API reports 'unverified' with no certificate; realtime keeps 'created'.
    for (const rule of [
      { status: 'unverified', certificateStatus: '' },
      { status: 'created' },
    ]) {
      expect(
        getRuleStatusBadgeConfig(
          { ...rule, $createdAt: expiresIn(-DAY_MS) },
          NOW,
        ),
      ).toMatchObject({ variant: 'warning', label: 'Waiting for DNS' })
      expect(
        getRuleStatusBadgeConfig(
          { ...rule, $createdAt: expiresIn(-4 * DAY_MS) },
          NOW,
        ),
      ).toMatchObject({ variant: 'error', label: 'Verification failed' })
    }
  })

  test('keeps the certificate label for a failed certificate, and on a server that reports no certificate state', () => {
    for (const certificateStatus of [undefined, 'failed']) {
      expect(
        getRuleStatusBadgeConfig(
          { status: 'unverified', certificateStatus },
          NOW,
        ),
      ).toEqual({ variant: 'error', label: 'Certificate generation failed' })
    }
  })

  test('keeps the issuing badge while a blocked certificate is retried', () => {
    // A retry clears the logs but leaves the certificate status from before.
    expect(
      getRuleStatusBadgeConfig(
        { status: 'verifying', certificateStatus: 'blocked', logs: '' },
        NOW,
      ),
    ).toEqual(getDomainStatusBadgeConfig('verifying'))
  })

  test('tells a verifying rule blocked on a DNS record to add it, without Retry', () => {
    const rule = {
      status: 'verifying',
      certificateStatus: 'blocked',
      logs: 'Add a CNAME record for _acme-challenge.app.example.com.',
    }
    expect(getRuleStatusBadgeConfig(rule, NOW)).toEqual({
      variant: 'warning',
      label: 'Certificate blocked',
      hint: 'The certificate is waiting on a DNS record. Add the record shown in View logs.',
    })
    expect(canRetryRule(rule, NOW)).toBe(false)
    expect(canViewRuleLogs(rule)).toBe(true)
  })

  test('keeps the domain status badge for a rule that is not verified', () => {
    for (const status of ['verifying', 'unverified']) {
      expect(
        getRuleStatusBadgeConfig(
          {
            status,
            expireAt: expiresIn(-DAY_MS),
            certificateStatus: 'failed',
          },
          NOW,
        ),
      ).toEqual(getDomainStatusBadgeConfig(status))
    }
  })
})

describe('getLaggingRegions', () => {
  test('returns the regions that do not see a record others already see', () => {
    const missing = region('nyc', 'missing')
    const mismatch = region('sfo', 'mismatch')
    expect(
      getLaggingRegions({
        regions: [region('fra', 'verified'), missing, mismatch],
      }),
    ).toEqual([missing, mismatch])
  })

  test('returns no regions when the only ones without the record failed their lookup', () => {
    expect(
      getLaggingRegions({
        regions: [region('fra', 'verified'), region('nyc', 'failed')],
      }),
    ).toEqual([])
  })

  test('returns no regions when no region sees the record', () => {
    expect(
      getLaggingRegions({
        regions: [region('fra', 'missing'), region('nyc', 'mismatch')],
      }),
    ).toEqual([])
  })

  test('returns no regions on a server that reports none', () => {
    expect(getLaggingRegions({})).toEqual([])
    expect(getLaggingRegions({ regions: [] })).toEqual([])
  })
})

describe('regional DNS checks', () => {
  const domain = 'app.example.com'
  const waiting = {
    status: 'unverified',
    certificateStatus: '',
    domain,
    $createdAt: expiresIn(-DAY_MS),
  }

  test('shows a record some regions already see as propagating', () => {
    const records = [
      {
        type: 'CNAME',
        status: 'missing',
        regions: [region('fra', 'verified'), region('nyc', 'missing')],
      },
    ]
    expect(getRuleStatusBadgeConfig({ ...waiting, records }, NOW)).toEqual({
      variant: 'warning',
      label: 'Propagating',
      hint: "Some regions don't see your new record yet. Appwrite keeps checking, and you don't need to change anything.",
    })
    expect(hasWrongDnsRecord(domain, records)).toBe(false)
  })

  test('does not show a wrong value some regions already see as wrong', () => {
    const records = [
      {
        type: 'CNAME',
        status: 'mismatch',
        regions: [region('fra', 'verified'), region('nyc', 'mismatch')],
      },
    ]
    expect(hasWrongDnsRecord(domain, records)).toBe(false)
    expect(
      getRuleStatusBadgeConfig({ ...waiting, records }, NOW),
    ).toMatchObject({ variant: 'warning', label: 'Propagating' })
  })

  test('waits for DNS when the only regions without the record failed their lookup', () => {
    const record = {
      type: 'CNAME',
      regions: [region('fra', 'verified'), region('nyc', 'failed')],
    }
    expect(
      getRuleStatusBadgeConfig(
        { ...waiting, records: [{ ...record, status: 'missing' }] },
        NOW,
      ),
    ).toMatchObject({ variant: 'warning', label: 'Waiting for DNS' })
    expect(hasWrongDnsRecord(domain, [{ ...record, status: 'mismatch' }])).toBe(
      true,
    )
  })

  test('fails a propagating record once Appwrite stops checking', () => {
    const records = [
      {
        type: 'CNAME',
        status: 'missing',
        regions: [region('fra', 'verified'), region('nyc', 'missing')],
      },
    ]
    expect(
      getRuleStatusBadgeConfig(
        { ...waiting, $createdAt: expiresIn(-4 * DAY_MS), records },
        NOW,
      ),
    ).toMatchObject({ variant: 'error', label: 'Verification failed' })
  })

  test('treats a CAA record as wrong only when no region sees the right value', () => {
    expect(
      hasWrongDnsRecord(domain, [
        {
          type: 'CAA',
          status: 'mismatch',
          regions: [region('fra', 'verified'), region('nyc', 'mismatch')],
        },
      ]),
    ).toBe(false)
    expect(
      hasWrongDnsRecord(domain, [{ type: 'CAA', status: 'mismatch' }]),
    ).toBe(true)
  })
})

describe('canViewRuleLogs', () => {
  test('hides logs on a verified rule no certificate check has written', () => {
    expect(canViewRuleLogs({ status: 'verified', logs: '' })).toBe(false)
    expect(canViewRuleLogs({ status: 'verified', logs: [] })).toBe(false)
    expect(canViewRuleLogs({ status: 'verified' })).toBe(false)
  })

  test('shows logs on a verified rule a certificate check has written', () => {
    expect(canViewRuleLogs({ status: 'verified', logs: ISSUED })).toBe(true)
    expect(canViewRuleLogs({ status: 'verified', logs: WARNING })).toBe(true)
    expect(canViewRuleLogs({ status: 'verified', logs: [WARNING] })).toBe(true)
  })

  test('shows logs on a rule that is not verified, even when empty', () => {
    expect(canViewRuleLogs({ status: 'verifying', logs: '' })).toBe(true)
    expect(canViewRuleLogs({ status: 'unverified', logs: '' })).toBe(true)
    expect(canViewRuleLogs({ status: 'created', logs: '' })).toBe(true)
  })
})

describe('canRetryRule', () => {
  test('retries a rule whose verification has not succeeded', () => {
    expect(canRetryRule({ status: 'created' }, NOW)).toBe(true)
    expect(canRetryRule({ status: 'unverified' }, NOW)).toBe(true)
    expect(canRetryRule({ status: 'verifying' }, NOW)).toBe(false)
  })

  test('retries a verified rule whose renewal failed or is blocked, or whose certificate expired', () => {
    for (const certificateStatus of ['failed', 'blocked']) {
      expect(
        canRetryRule(
          {
            status: 'verified',
            expireAt: expiresIn(DAY_MS),
            certificateStatus,
          },
          NOW,
        ),
      ).toBe(true)
    }
    expect(
      canRetryRule(
        { status: 'verified', expireAt: expiresIn(-1), certificateStatus: '' },
        NOW,
      ),
    ).toBe(true)
  })

  test('does not retry a healthy certificate', () => {
    for (const certificateStatus of ['issued', 'renewing', 'expiring', '']) {
      expect(
        canRetryRule(
          {
            status: 'verified',
            expireAt: expiresIn(DAY_MS),
            certificateStatus,
          },
          NOW,
        ),
      ).toBe(false)
    }
    expect(canRetryRule({ status: 'verified' }, NOW)).toBe(false)
    expect(
      canRetryRule({ status: 'verified', expireAt: 'not a date' }, NOW),
    ).toBe(false)
  })
})

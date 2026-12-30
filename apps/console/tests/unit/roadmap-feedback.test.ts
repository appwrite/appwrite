import { describe, expect, test } from 'bun:test'
import {
  findRoadmapFeedbackOrganizationId,
  isRoadmapFeedbackAccountAge,
} from '@/lib/console-banners/roadmap-feedback-audience'
import {
  formatRoadmapFeedbackMessage,
  isRoadmapFeedbackReady,
  MAX_ROADMAP_ANSWER_LENGTH,
} from '@/lib/feedback'

const NOW = new Date('2026-12-17T12:00:00.000Z')
const DAY_MS = 24 * 60 * 60 * 1000

function daysBefore(days: number): string {
  return new Date(NOW.getTime() - days * DAY_MS).toISOString()
}

describe('isRoadmapFeedbackAccountAge', () => {
  test('asks accounts that signed up 90 days ago or earlier', () => {
    expect(isRoadmapFeedbackAccountAge(daysBefore(90), NOW)).toBe(true)
    expect(isRoadmapFeedbackAccountAge(daysBefore(400), NOW)).toBe(true)
  })

  test('skips newer accounts', () => {
    expect(isRoadmapFeedbackAccountAge(daysBefore(89), NOW)).toBe(false)
    expect(isRoadmapFeedbackAccountAge(daysBefore(0), NOW)).toBe(false)
  })

  test('skips accounts without a readable registration date', () => {
    expect(isRoadmapFeedbackAccountAge(undefined, NOW)).toBe(false)
    expect(isRoadmapFeedbackAccountAge('', NOW)).toBe(false)
    expect(isRoadmapFeedbackAccountAge('not a date', NOW)).toBe(false)
  })
})

describe('findRoadmapFeedbackOrganizationId', () => {
  const free = { $id: 'free', billingPlan: 'tier-0' }
  const start = {
    $id: 'start',
    billingPlan: 'tier-1',
    billingPlanId: 'tier-1-1',
  }
  const pro = { $id: 'pro', billingPlan: 'tier-1', billingPlanId: 'tier-1' }
  const scale = { $id: 'scale', billingPlan: 'tier-2' }
  const education = { $id: 'education', billingPlan: 'auto-1' }
  const enterprise = { $id: 'enterprise', billingPlan: 'ent-acme' }

  test('asks an organization on any plan', () => {
    for (const organization of [
      free,
      start,
      pro,
      scale,
      education,
      enterprise,
    ]) {
      expect(findRoadmapFeedbackOrganizationId([organization])).toBe(
        organization.$id,
      )
    }
  })

  test('prefers the organization being viewed', () => {
    expect(findRoadmapFeedbackOrganizationId([pro, free], 'free')).toBe('free')
    expect(findRoadmapFeedbackOrganizationId([free, scale], 'scale')).toBe(
      'scale',
    )
  })

  test('falls back to the first organization', () => {
    expect(findRoadmapFeedbackOrganizationId([free, pro])).toBe('free')
    expect(findRoadmapFeedbackOrganizationId([free, pro], 'elsewhere')).toBe(
      'free',
    )
  })

  test('skips accounts without an organization', () => {
    expect(findRoadmapFeedbackOrganizationId([])).toBeUndefined()
    expect(findRoadmapFeedbackOrganizationId(undefined)).toBeUndefined()
  })
})

describe('isRoadmapFeedbackReady', () => {
  test('needs at least one answer', () => {
    expect(
      isRoadmapFeedbackReady({ useful: '', missing: '  ', priority: '' }),
    ).toBe(false)
    expect(
      isRoadmapFeedbackReady({ useful: '', missing: 'Backups', priority: '' }),
    ).toBe(true)
  })

  test('rejects an answer over the length limit', () => {
    expect(
      isRoadmapFeedbackReady({
        useful: 'x'.repeat(MAX_ROADMAP_ANSWER_LENGTH + 1),
        missing: '',
        priority: 'Backups',
      }),
    ).toBe(false)
  })
})

describe('formatRoadmapFeedbackMessage', () => {
  test('files each answer under its question and marks skipped ones', () => {
    expect(
      formatRoadmapFeedbackMessage({
        useful: '  Sites  ',
        missing: '',
        priority: 'Read replicas',
      }),
    ).toBe(
      [
        '[2027 roadmap feedback]',
        'Most useful in 2026:\nSites',
        'Missing or harder than it should be:\nNo answer',
        'One thing to build or fix in 2027:\nRead replicas',
      ].join('\n\n'),
    )
  })
})

import { describe, expect, test } from 'bun:test'
import {
  buildBlockApplyPlan,
  isInactivityPause,
  stepKey,
} from '@/components/pages/blocks/apply/plan'

describe('buildBlockApplyPlan', () => {
  test('orders projects, then the organization, then users', () => {
    const steps = buildBlockApplyPlan({
      users: 'u1,a@b.co',
      org: 'org1',
      projects: 'p1, p2',
    })
    expect(steps.map(stepKey)).toEqual([
      'project:p1',
      'project:p2',
      'organization:org1',
      'user:u1',
      'user:a@b.co',
    ])
  })

  test('deduplicates IDs and ignores blank params', () => {
    const steps = buildBlockApplyPlan({ projects: 'p1 p1\np2', org: '  ', users: '' })
    expect(steps.map(stepKey)).toEqual(['project:p1', 'project:p2'])
  })

  test('returns no steps for an empty link', () => {
    expect(buildBlockApplyPlan({})).toEqual([])
  })
})

describe('isInactivityPause', () => {
  test('matches Free-plan inactivity pauses only', () => {
    expect(isInactivityPause('Project paused due to inactivity')).toBe(true)
    expect(isInactivityPause('Phishing')).toBe(false)
    expect(isInactivityPause(null)).toBe(false)
  })
})

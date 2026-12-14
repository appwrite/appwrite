import { describe, expect, test } from 'bun:test'
import type { Models } from '@appwrite.io/console'
import { shareLatestDeployment } from '@/lib/utils/deployment-status'

const current = {
  name: 'Checkout',
  live: false,
  latestDeploymentId: 'build-2',
  latestDeploymentCreatedAt: '2026-01-02T00:00:00.000Z',
  latestDeploymentStatus: 'building',
} satisfies Partial<Models.Function & Models.Site>

describe('function and site deployment updates', () => {
  test('keeps a newer build when a stale response updates the settings', () => {
    const incoming = {
      ...current,
      name: 'Store',
      latestDeploymentId: 'build-1',
      latestDeploymentCreatedAt: '2026-01-01T00:00:00.000Z',
      latestDeploymentStatus: 'ready',
    }

    expect(shareLatestDeployment(current, incoming)).toEqual({
      ...current,
      name: 'Store',
    })
  })

  test('accepts a status change on the same deployment', () => {
    const failed = { ...current, latestDeploymentStatus: 'failed' }
    expect(shareLatestDeployment(current, failed)).toEqual(failed)
  })

  test('leaves other query results untouched', () => {
    const list = { total: 1, deployments: [current] }
    expect(shareLatestDeployment(current, list)).toBe(list)
    expect(shareLatestDeployment(undefined, current)).toBe(current)
  })
})

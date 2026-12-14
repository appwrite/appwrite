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

  test('accepts progress and completion on the same deployment', () => {
    const processing = { ...current, latestDeploymentStatus: 'processing' }
    expect(shareLatestDeployment(processing, current)).toEqual(current)
    const failed = { ...current, latestDeploymentStatus: 'failed' }
    expect(shareLatestDeployment(current, failed)).toEqual(failed)
  })

  test('applies delayed settings without moving the same build backwards', () => {
    const settings = {
      ...current,
      name: 'Store',
      latestDeploymentStatus: 'processing',
    }

    expect(shareLatestDeployment(current, settings)).toEqual({
      ...current,
      name: 'Store',
    })
  })

  test('keeps a completed build when a delayed live response arrives', () => {
    const ready = { ...current, live: true, latestDeploymentStatus: 'ready' }
    expect(shareLatestDeployment(ready, { ...current, live: true })).toEqual(
      ready,
    )
  })

  test('starts over when a different build is queued', () => {
    const queued = {
      ...current,
      latestDeploymentId: 'build-3',
      latestDeploymentCreatedAt: '2026-01-03T00:00:00.000Z',
      latestDeploymentStatus: 'waiting',
    }
    expect(shareLatestDeployment(current, queued)).toEqual(queued)
  })

  test('leaves other query results untouched', () => {
    const list = { total: 1, deployments: [current] }
    expect(shareLatestDeployment(current, list)).toBe(list)
    expect(shareLatestDeployment(undefined, current)).toBe(current)
  })
})

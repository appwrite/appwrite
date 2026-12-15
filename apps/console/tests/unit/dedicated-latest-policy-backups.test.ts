/**
 * A policy's "Previous" backup on the backups page must not depend on the
 * page being shown. Backups cannot be filtered by policy, so they are read
 * newest first until every policy is resolved.
 */

import { describe, expect, test } from 'bun:test'
import type { Models } from '@appwrite.io/console'
import { findLatestPolicyBackups } from '@/lib/react-query/hooks/dedicated-database-backups'

const NOW = Date.UTC(2026, 11, 15, 12, 0)

/** An Appwrite datetime the given number of hours before now. */
function hoursAgo(hours: number) {
  return new Date(NOW - hours * 60 * 60 * 1000).toISOString()
}

function policy($id: string, createdHoursAgo: number) {
  return { $id, $createdAt: hoursAgo(createdHoursAgo) }
}

function backup(
  $id: string,
  createdHoursAgo: number,
  policyId: string,
  status = 'completed',
) {
  return {
    $id,
    $createdAt: hoursAgo(createdHoursAgo),
    policyId,
    status,
  } as Models.DedicatedDatabaseBackup
}

/** One completed backup an hour for `count` hours, newest first. */
function hourly(count: number, policyId = 'hourly', fromHour = 1) {
  return Array.from({ length: count }, (_, index) =>
    backup(`${policyId}-${index}`, fromHour + index, policyId),
  )
}

/** Serves `backups` (newest first) a page at a time, as the API does with a cursor. */
function backupsApi(backups: Models.DedicatedDatabaseBackup[]) {
  const cursors: (string | null)[] = []
  const load = async (cursor: string | null, limit: number) => {
    cursors.push(cursor)
    const start =
      cursor === null ? 0 : backups.findIndex((item) => item.$id === cursor) + 1
    return backups.slice(start, start + limit)
  }
  return { cursors, load }
}

describe('findLatestPolicyBackups', () => {
  test("takes each policy's newest restorable backup", async () => {
    const { load } = backupsApi([
      backup('manual', 1, ''),
      backup('daily-failed', 2, 'daily', 'failed'),
      backup('hourly-new', 3, 'hourly', 'verified'),
      backup('daily-new', 4, 'daily'),
      backup('hourly-old', 5, 'hourly'),
      backup('daily-old', 28, 'daily'),
    ])

    const result = await findLatestPolicyBackups(
      [policy('daily', 100), policy('hourly', 100)],
      load,
    )

    expect(Object.keys(result.backups).sort()).toEqual(['daily', 'hourly'])
    expect(result.backups.daily.$id).toBe('daily-new')
    expect(result.backups.hourly.$id).toBe('hourly-new')
    expect(result.inFlight).toBe(false)
  })

  test('stops reading once every policy has a backup', async () => {
    const { cursors, load } = backupsApi(hourly(250))

    const result = await findLatestPolicyBackups([policy('hourly', 300)], load)

    expect(result.backups.hourly.$id).toBe('hourly-0')
    expect(cursors).toEqual([null])
  })

  test('reads on past the first page for an older policy backup', async () => {
    const { cursors, load } = backupsApi([
      ...hourly(150),
      backup('weekly-latest', 151, 'weekly'),
      backup('weekly-older', 320, 'weekly'),
    ])

    const result = await findLatestPolicyBackups(
      [policy('hourly', 400), policy('weekly', 400)],
      load,
    )

    expect(result.backups.weekly.$id).toBe('weekly-latest')
    expect(cursors).toEqual([null, 'hourly-99'])
  })

  test('stops at a policy that has no backups once it is older than them', async () => {
    const { cursors, load } = backupsApi(hourly(250))

    const result = await findLatestPolicyBackups(
      [policy('hourly', 300), policy('new', 0.5)],
      load,
    )

    expect(Object.keys(result.backups)).toEqual(['hourly'])
    expect(cursors).toEqual([null])
  })

  test("reports a policy's backup queued or running after its latest", async () => {
    const { load } = backupsApi([
      backup('daily-running', 1, 'daily', 'running'),
      backup('manual-pending', 2, '', 'pending'),
      backup('daily-done', 24, 'daily'),
    ])

    const result = await findLatestPolicyBackups([policy('daily', 100)], load)

    expect(result.backups.daily.$id).toBe('daily-done')
    expect(result.inFlight).toBe(true)
  })

  test("reports a policy's first backup while it runs", async () => {
    const { load } = backupsApi([
      backup('first-run', 0.1, 'daily', 'pending'),
      ...hourly(5),
    ])

    const result = await findLatestPolicyBackups(
      [policy('daily', 0.2), policy('hourly', 100)],
      load,
    )

    expect(result.backups.daily).toBeUndefined()
    expect(result.inFlight).toBe(true)
  })

  test('ignores backups in flight that are manual or older than the latest', async () => {
    const { load } = backupsApi([
      backup('manual-running', 1, '', 'running'),
      backup('daily-done', 2, 'daily'),
      backup('daily-stuck', 30, 'daily', 'running'),
    ])

    const result = await findLatestPolicyBackups([policy('daily', 100)], load)

    expect(result.backups.daily.$id).toBe('daily-done')
    expect(result.inFlight).toBe(false)
  })

  test('sends no request without policies', async () => {
    const { cursors, load } = backupsApi(hourly(3))

    const result = await findLatestPolicyBackups([], load)

    expect(result).toEqual({ backups: {}, inFlight: false })
    expect(cursors).toEqual([])
  })
})

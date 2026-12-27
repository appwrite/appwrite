import { describe, expect, test } from 'bun:test'
import {
  lifecycleBanner,
  NOTICE_DAYS,
  type RuntimeWithLifecycle,
} from '@/lib/runtime-lifecycle'

const runtime = (fields: Partial<RuntimeWithLifecycle>) =>
  ({ $id: 'node-22', ...fields }) as RuntimeWithLifecycle

const day = (value: string) => new Date(`${value}T00:00:00Z`)

describe('lifecycleBanner', () => {
  const node22 = {
    deprecatedAt: '2027-04-30T00:00:00.000+00:00',
    frozenAt: '2027-06-30T00:00:00.000+00:00',
    migratedAt: '2027-08-31T00:00:00.000+00:00',
    replacement: 'node-26',
  }

  test('shows nothing without lifecycle data or for an unknown stage', () => {
    expect(lifecycleBanner(undefined, day('2027-01-01'))).toBeNull()
    expect(lifecycleBanner(runtime({}), day('2027-01-01'))).toBeNull()
    expect(
      lifecycleBanner(runtime({ stage: 'sunset' }), day('2027-01-01')),
    ).toBeNull()
    // A stage this console doesn't know shows nothing, even with dates that have passed.
    expect(
      lifecycleBanner(
        runtime({ stage: 'sunset', ...node22 }),
        day('2027-07-01'),
      ),
    ).toBeNull()
  })

  test(`gives a notice from ${NOTICE_DAYS} days before end of life`, () => {
    const supported = runtime({ stage: 'supported', ...node22 })

    expect(lifecycleBanner(supported, day('2027-01-29'))).toBeNull()
    expect(lifecycleBanner(supported, day('2027-01-31'))).toEqual({
      kind: 'notice',
      deprecatedAt: day('2027-04-30'),
      frozenAt: day('2027-06-30'),
    })
    expect(
      lifecycleBanner(runtime({ stage: 'supported' }), day('2027-01-31')),
    ).toBeNull()
  })

  test('warns while deprecated, with the freeze date and replacement', () => {
    expect(
      lifecycleBanner(
        runtime({ stage: 'deprecated', ...node22 }),
        day('2027-05-01'),
      ),
    ).toEqual({
      kind: 'deprecated',
      frozenAt: day('2027-06-30'),
      replacement: 'node-26',
    })
  })

  test('follows the dates past the stage the server computed', () => {
    // Fetched while supported, then left open past the freeze date.
    expect(
      lifecycleBanner(
        runtime({ stage: 'supported', ...node22 }),
        day('2027-07-01'),
      ),
    ).toEqual({
      kind: 'frozen',
      migratedAt: day('2027-08-31'),
      replacement: 'node-26',
    })
    expect(
      lifecycleBanner(
        runtime({ stage: 'supported', ...node22 }),
        day('2027-05-01'),
      ),
    ).toEqual({
      kind: 'deprecated',
      frozenAt: day('2027-06-30'),
      replacement: 'node-26',
    })
  })

  test('errors once frozen, migrated or removed', () => {
    for (const stage of ['frozen', 'migrated', 'removed'])
      expect(
        lifecycleBanner(runtime({ stage, ...node22 }), day('2027-07-01')),
      ).toEqual({
        kind: 'frozen',
        migratedAt: day('2027-08-31'),
        replacement: 'node-26',
      })
  })
})

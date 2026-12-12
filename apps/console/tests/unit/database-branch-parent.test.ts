import { describe, expect, test } from 'bun:test'
import { BlockMode, BlockResourceType } from '@appwrite.io/console'
import type { Models } from '@appwrite.io/console'
import {
  DatabaseBranchParentState,
  canCreateDatabaseBranch,
  databaseBranchCreateDisabledReason,
  databaseBranchCreateNotice,
  databaseBranchParentNotice,
  databaseBranchParentState,
  isDatabaseBranchParentBlocked,
  isDatabaseBranchParentPaused,
} from '@/lib/databases/database-branch-parent'

const DATABASE_ID = 'ordersprod00000000000001'

const DAY_MS = 24 * 60 * 60 * 1_000

function block(overrides: Partial<Models.Block> = {}): Models.Block {
  return {
    $createdAt: '2026-12-01T00:00:00.000+00:00',
    resourceType: BlockResourceType.Databases,
    resourceId: DATABASE_ID,
    mode: BlockMode.Full,
    expiredAt: null,
    ...overrides,
  }
}

function parent(
  overrides: Partial<Parameters<typeof databaseBranchParentState>[0]> = {},
) {
  return {
    databaseId: DATABASE_ID,
    status: 'ready',
    blocks: [],
    organizationReadonly: false,
    ...overrides,
  }
}

describe('isDatabaseBranchParentPaused', () => {
  test('treats paused and pausing databases as paused', () => {
    expect(isDatabaseBranchParentPaused('paused')).toBe(true)
    expect(isDatabaseBranchParentPaused('pausing')).toBe(true)
    expect(isDatabaseBranchParentPaused(' Paused ')).toBe(true)
  })

  test('does not treat a running, idle or resuming database as paused', () => {
    expect(isDatabaseBranchParentPaused('ready')).toBe(false)
    expect(isDatabaseBranchParentPaused('inactive')).toBe(false)
    expect(isDatabaseBranchParentPaused('resuming')).toBe(false)
    expect(isDatabaseBranchParentPaused(null)).toBe(false)
    expect(isDatabaseBranchParentPaused(undefined)).toBe(false)
  })
})

describe('isDatabaseBranchParentBlocked', () => {
  test('matches a full block on this database or on all databases', () => {
    expect(isDatabaseBranchParentBlocked([block()], DATABASE_ID)).toBe(true)
    expect(
      isDatabaseBranchParentBlocked([block({ resourceId: '' })], DATABASE_ID),
    ).toBe(true)
  })

  test('matches a full block on the whole project', () => {
    expect(
      isDatabaseBranchParentBlocked(
        [block({ resourceType: BlockResourceType.Projects, resourceId: 'x' })],
        DATABASE_ID,
      ),
    ).toBe(true)
  })

  test('ignores read-only, expired, other-database and other-resource blocks', () => {
    expect(
      isDatabaseBranchParentBlocked(
        [block({ mode: BlockMode.Readonly })],
        DATABASE_ID,
      ),
    ).toBe(false)
    expect(
      isDatabaseBranchParentBlocked(
        [block({ expiredAt: new Date(Date.now() - DAY_MS).toISOString() })],
        DATABASE_ID,
      ),
    ).toBe(false)
    expect(
      isDatabaseBranchParentBlocked(
        [block({ resourceId: 'anotherdatabase000000001' })],
        DATABASE_ID,
      ),
    ).toBe(false)
    expect(
      isDatabaseBranchParentBlocked(
        [block({ resourceType: BlockResourceType.Functions, resourceId: '' })],
        DATABASE_ID,
      ),
    ).toBe(false)
    expect(isDatabaseBranchParentBlocked(null, DATABASE_ID)).toBe(false)
  })

  test('keeps a block that has not expired yet', () => {
    expect(
      isDatabaseBranchParentBlocked(
        [block({ expiredAt: new Date(Date.now() + DAY_MS).toISOString() })],
        DATABASE_ID,
      ),
    ).toBe(true)
  })
})

describe('databaseBranchParentState', () => {
  test('is available for a running or merely idle database', () => {
    expect(databaseBranchParentState(parent())).toBe(
      DatabaseBranchParentState.Available,
    )
    expect(databaseBranchParentState(parent({ status: 'inactive' }))).toBe(
      DatabaseBranchParentState.Available,
    )
  })

  test('is paused while the database is paused or pausing', () => {
    expect(databaseBranchParentState(parent({ status: 'paused' }))).toBe(
      DatabaseBranchParentState.Paused,
    )
    expect(databaseBranchParentState(parent({ status: 'pausing' }))).toBe(
      DatabaseBranchParentState.Paused,
    )
  })

  test('is suspended when the organization is read-only or the database is blocked', () => {
    expect(
      databaseBranchParentState(parent({ organizationReadonly: true })),
    ).toBe(DatabaseBranchParentState.Suspended)
    expect(databaseBranchParentState(parent({ blocks: [block()] }))).toBe(
      DatabaseBranchParentState.Suspended,
    )
  })

  test('prefers suspended over paused, because resuming alone does not restore access', () => {
    expect(
      databaseBranchParentState(
        parent({ status: 'paused', organizationReadonly: true }),
      ),
    ).toBe(DatabaseBranchParentState.Suspended)
  })
})

describe('canCreateDatabaseBranch', () => {
  test('lets PostgreSQL branch a paused database', () => {
    expect(canCreateDatabaseBranch('postgresql', 'paused')).toBe(true)
    expect(canCreateDatabaseBranch('postgresql', 'ready')).toBe(true)
    expect(
      databaseBranchCreateDisabledReason(
        'postgresql',
        parent({ status: 'paused' }),
      ),
    ).toBe(undefined)
  })

  test('needs a running database for MySQL', () => {
    expect(canCreateDatabaseBranch('mysql', 'paused')).toBe(false)
    expect(canCreateDatabaseBranch('mysql', 'pausing')).toBe(false)
    expect(canCreateDatabaseBranch('mysql', 'ready')).toBe(true)
    expect(
      databaseBranchCreateDisabledReason('mysql', parent({ status: 'paused' })),
    ).toBe(
      'MySQL needs a running database to create a branch. Resume the database first.',
    )
    expect(
      databaseBranchCreateDisabledReason('mysql', parent({ status: 'ready' })),
    ).toBe(undefined)
  })

  test.each(['postgresql', 'mysql'] as const)(
    'disables creating a %s branch while the organization is read-only',
    (engine) => {
      for (const status of ['ready', 'paused']) {
        expect(
          databaseBranchCreateDisabledReason(
            engine,
            parent({ status, organizationReadonly: true }),
          ),
        ).toBe('Branches cannot be created until the suspension is lifted.')
      }
    },
  )
})

describe('databaseBranchParentNotice', () => {
  test('shows nothing while the database is available', () => {
    expect(
      databaseBranchParentNotice(DatabaseBranchParentState.Available, 'mysql'),
    ).toBe(null)
    expect(
      databaseBranchCreateNotice(DatabaseBranchParentState.Available),
    ).toBe(null)
  })

  test('says paused branches can be listed and deleted but not connected to or woken', () => {
    const postgres = databaseBranchParentNotice(
      DatabaseBranchParentState.Paused,
      'postgresql',
    )
    expect(postgres?.title).toBe(
      'Branches are unavailable while the database is paused',
    )
    expect(postgres?.description).toContain(
      'You can still list, create and delete branches',
    )
    expect(postgres?.description).toContain(
      'you cannot connect to them or wake them until the database is resumed',
    )

    const mysql = databaseBranchParentNotice(
      DatabaseBranchParentState.Paused,
      'mysql',
    )
    expect(mysql?.description).toContain(
      'You can still list and delete branches',
    )
    expect(mysql?.description).toContain(
      'MySQL also needs a running database to create a branch.',
    )
  })

  test('says suspended branches cannot be woken until the suspension is lifted', () => {
    const notice = databaseBranchParentNotice(
      DatabaseBranchParentState.Suspended,
      'postgresql',
    )
    expect(notice?.title).toBe(
      'Branches are unavailable while the database is suspended',
    )
    expect(notice?.description).toBe(
      'Branches cannot be connected to or woken until the suspension is lifted.',
    )
  })

  test('never promises a connection to a new branch of a paused or suspended database', () => {
    expect(databaseBranchCreateNotice(DatabaseBranchParentState.Paused)).toBe(
      'This database is paused. You cannot connect to the new branch until the database is resumed.',
    )
    expect(
      databaseBranchCreateNotice(DatabaseBranchParentState.Suspended),
    ).toBe(
      'This database is suspended. You cannot connect to the new branch until the suspension is lifted.',
    )
  })
})

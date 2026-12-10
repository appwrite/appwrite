import { BlockMode, BlockResourceType } from '@appwrite.io/console'
import type { Models } from '@appwrite.io/console'
import { coerceTrimmedString } from '@/lib/databases/dedicated-database-status'
import type { NativeDedicatedEngine } from '@/lib/databases/native-dedicated-engine'
import { translate, type Translator } from '@/lib/i18n/translate'
import { isBlockActive } from '@/lib/project-blocks'

const PAUSED_STATUSES: ReadonlySet<string> = new Set(['pausing', 'paused'])

const ENGINES_BRANCHING_WHILE_PAUSED: ReadonlySet<NativeDedicatedEngine> =
  new Set<NativeDedicatedEngine>(['postgresql'])

export const DatabaseBranchParentState = {
  Available: 'available',
  Paused: 'paused',
  Suspended: 'suspended',
} as const

export type DatabaseBranchParentState =
  (typeof DatabaseBranchParentState)[keyof typeof DatabaseBranchParentState]

export type DatabaseBranchParent = {
  databaseId: string
  status: string | null | undefined
  blocks: readonly Models.Block[] | null | undefined
  organizationReadonly: boolean
}

export type DatabaseBranchParentNotice = {
  title: string
  description: string
}

export function isDatabaseBranchParentPaused(
  status: string | null | undefined,
): boolean {
  return PAUSED_STATUSES.has(coerceTrimmedString(status).toLowerCase())
}

export function isDatabaseBranchParentBlocked(
  blocks: readonly Models.Block[] | null | undefined,
  databaseId: string,
): boolean {
  return (blocks ?? []).some((block) => {
    if (block.mode !== BlockMode.Full || !isBlockActive(block)) return false
    if (block.resourceType === BlockResourceType.Projects) return true
    if (block.resourceType !== BlockResourceType.Databases) return false
    const resourceId = block.resourceId?.trim() ?? ''
    return resourceId === '' || resourceId === databaseId
  })
}

export function databaseBranchParentState(
  parent: DatabaseBranchParent,
): DatabaseBranchParentState {
  if (
    parent.organizationReadonly ||
    isDatabaseBranchParentBlocked(parent.blocks, parent.databaseId)
  ) {
    return DatabaseBranchParentState.Suspended
  }
  if (isDatabaseBranchParentPaused(parent.status)) {
    return DatabaseBranchParentState.Paused
  }
  return DatabaseBranchParentState.Available
}

export function canCreateDatabaseBranch(
  engine: NativeDedicatedEngine,
  status: string | null | undefined,
): boolean {
  return (
    ENGINES_BRANCHING_WHILE_PAUSED.has(engine) ||
    !isDatabaseBranchParentPaused(status)
  )
}

export function databaseBranchCreateDisabledReason(
  engine: NativeDedicatedEngine,
  parent: Pick<DatabaseBranchParent, 'status' | 'organizationReadonly'>,
  t: Translator = translate,
): string | undefined {
  if (parent.organizationReadonly) {
    return t('Branches cannot be created until the suspension is lifted.')
  }
  if (canCreateDatabaseBranch(engine, parent.status)) return undefined
  return t(
    'MySQL needs a running database to create a branch. Resume the database first.',
  )
}

export function databaseBranchParentNotice(
  state: DatabaseBranchParentState,
  engine: NativeDedicatedEngine,
  t: Translator = translate,
): DatabaseBranchParentNotice | null {
  switch (state) {
    case DatabaseBranchParentState.Paused:
      return {
        title: t('Branches are unavailable while the database is paused'),
        description: ENGINES_BRANCHING_WHILE_PAUSED.has(engine)
          ? t(
              'You can still list, create and delete branches, but you cannot connect to them or wake them until the database is resumed. Resume it in Settings.',
            )
          : t(
              'You can still list and delete branches, but you cannot connect to them or wake them until the database is resumed. MySQL also needs a running database to create a branch. Resume it in Settings.',
            ),
      }
    case DatabaseBranchParentState.Suspended:
      return {
        title: t('Branches are unavailable while the database is suspended'),
        description: t(
          'Branches cannot be connected to or woken until the suspension is lifted.',
        ),
      }
    default:
      return null
  }
}

export function databaseBranchCreateNotice(
  state: DatabaseBranchParentState,
  t: Translator = translate,
): string | null {
  switch (state) {
    case DatabaseBranchParentState.Paused:
      return t(
        'This database is paused. You cannot connect to the new branch until the database is resumed.',
      )
    case DatabaseBranchParentState.Suspended:
      return t(
        'This database is suspended. You cannot connect to the new branch until the suspension is lifted.',
      )
    default:
      return null
  }
}

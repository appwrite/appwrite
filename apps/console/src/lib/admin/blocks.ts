import { BlockResourceType } from '@appwrite.io/console'

/**
 * How blocked a user, organization, project or resource is, for the one badge
 * Admin shows wherever it lists one. `detail` says what the block covers.
 */
export type BlockState = {
  level: 'full' | 'partial' | 'readOnly'
  detail: string
}

type Block = { resourceType: string; resourceId?: string; mode?: string }

export const BLOCK_LEVEL_LABELS: Record<BlockState['level'], string> = {
  full: 'Blocked',
  partial: 'Partly blocked',
  readOnly: 'Read-only',
}

/** Organization statuses that accept writes; anything else can be unblocked. */
const ACTIVE_ORGANIZATION_STATUSES = new Set(['active', 'draft'])

export function isBlockedOrganization(status: string | undefined | null) {
  return !!status && !ACTIVE_ORGANIZATION_STATUSES.has(status)
}

export function userBlockState(
  user: { status?: boolean } | undefined | null,
): BlockState | undefined {
  return user?.status === false
    ? { level: 'full', detail: 'Console requests and sign-in are refused.' }
    : undefined
}

/** A blocked organization is read-only: its status says why. */
export function organizationBlockState(
  organization: { status?: string } | undefined | null,
): BlockState | undefined {
  const status = organization?.status
  if (!isBlockedOrganization(status)) return undefined
  return {
    level: 'full',
    detail:
      status === 'readonly'
        ? 'Read-only: writes to its projects are refused.'
        : `Status ${status}: writes to its projects are refused.`,
  }
}

/** A project's blocks: the whole project, or some of its resources. */
export function projectBlockState(
  blocks: readonly Block[] | undefined | null,
): BlockState | undefined {
  if (!blocks?.length) return undefined
  if (
    blocks.some((block) => block.resourceType === BlockResourceType.Projects)
  ) {
    return { level: 'full', detail: 'Every request to the project is refused.' }
  }
  return {
    level: 'partial',
    detail: `Blocked: ${blocks.map(describeBlock).join(', ')}.`,
  }
}

/**
 * A resource's block among its project's: one on the resource, or on every
 * resource of its type. A block on the whole project shows on the project.
 */
export function resourceBlockState(
  blocks: readonly Block[] | undefined | null,
  resourceType: string,
  resourceId: string,
): BlockState | undefined {
  const block = blocks?.find(
    (item) =>
      item.resourceType === resourceType &&
      (!item.resourceId || item.resourceId === resourceId),
  )
  if (!block) return undefined
  return isReadOnlyBlock(block)
    ? {
        level: 'readOnly',
        detail: `${describeBlock(block)}: writes are refused, reads are served.`,
      }
    : {
        level: 'full',
        detail: `${describeBlock(block)}: every request is refused.`,
      }
}

/** Cloud says `readOnly`; the SDK's `BlockMode` enum says `readonly`. */
export function isReadOnlyBlock(block: { mode?: string }) {
  return block.mode?.toLowerCase() === 'readonly'
}

function describeBlock(block: Block) {
  return block.resourceId
    ? `${block.resourceType} ${block.resourceId}`
    : `every ${block.resourceType}`
}

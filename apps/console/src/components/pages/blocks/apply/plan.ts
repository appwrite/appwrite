import { parseBlockResourceIds } from '../parse-resource-ids'

/**
 * Search params of `/blocks/apply`, the page abuse reports link to.
 *
 * `/blocks/apply?projects=<id>,<id>&org=<teamId>&users=<userId|email>,...&reason=<text>&ref=<label>`
 *
 * Every param is optional; the page lists one step per ID and runs them only
 * after the operator confirms.
 */
export type BlockApplySearch = {
  /** Comma-separated project IDs to block as whole projects. */
  projects?: string
  /** Organization (team) ID to block. Blocking makes the organization read-only. */
  org?: string
  /** Comma-separated console user IDs or emails to block. */
  users?: string
  /** Reason recorded on every block. */
  reason?: string
  /** Free-text label of where the link came from, such as a report case. */
  ref?: string
}

export type BlockApplyStepKind = 'project' | 'organization' | 'user'

export type BlockApplyStep = {
  kind: BlockApplyStepKind
  /** Project ID, organization ID, user ID or email. */
  id: string
}

/** Organization and user block reasons are capped at 255 characters by the API. */
export const BLOCK_APPLY_REASON_MAX = 255

/**
 * Turn the link's params into ordered steps: projects first (stops serving at
 * once), then the organization, then user accounts. IDs are deduplicated.
 */
export function buildBlockApplyPlan(search: BlockApplySearch): BlockApplyStep[] {
  const steps: BlockApplyStep[] = []

  for (const id of parseBlockResourceIds(search.projects ?? '').ids) {
    steps.push({ kind: 'project', id })
  }

  const org = search.org?.trim()
  if (org) steps.push({ kind: 'organization', id: org })

  for (const id of parseBlockResourceIds(search.users ?? '').ids) {
    steps.push({ kind: 'user', id })
  }

  return steps
}

export function stepKey(step: BlockApplyStep): string {
  return `${step.kind}:${step.id}`
}

/** Inactivity pauses are Free-plan housekeeping, not abuse blocks. */
export function isInactivityPause(reason: string | null | undefined): boolean {
  return (reason ?? '').startsWith('Project paused due to inactivity')
}

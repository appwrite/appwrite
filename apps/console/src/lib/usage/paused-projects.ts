/**
 * A paused project refuses every usage read with 403 `project_paused`, yet its
 * pages stay mounted under the paused curtain and its loaders, the
 * organization's project cards and the alert previews still ask. So the
 * Console remembers which projects it has seen paused, at the same places it
 * learns their region (`setProjectRegion`), and the usage reads stop before
 * the request for those.
 *
 * Resuming fetches the project again, which clears it.
 */

type ProjectWithStatus = { $id?: string; status?: string } | null | undefined

const pausedProjectIds = new Set<string>()

/**
 * Record whether a project the API just returned is paused. A project read
 * without its `status` (a narrow `Query.select`) changes nothing.
 */
export function registerProjectStatus(project: ProjectWithStatus): void {
  if (!project?.$id || typeof project.status !== 'string') return
  if (project.status === 'paused') {
    pausedProjectIds.add(project.$id)
  } else {
    pausedProjectIds.delete(project.$id)
  }
}

/** Record the status of every project a list endpoint returned. */
export function registerProjectStatuses(
  projects: ProjectWithStatus[] | null | undefined,
): void {
  for (const project of projects ?? []) {
    registerProjectStatus(project)
  }
}

export function isProjectPaused(projectId: string): boolean {
  return pausedProjectIds.has(projectId)
}

/** Thrown instead of sending a usage read for a paused project. */
export class PausedProjectUsageError extends Error {
  constructor(readonly projectId: string) {
    super('Usage is unavailable while the project is paused.')
    this.name = 'PausedProjectUsageError'
  }
}

/** Call before every project-scoped `usage.listEvents` / `usage.listGauges`. */
export function assertProjectUsageReadable(projectId: string): void {
  if (isProjectPaused(projectId)) {
    throw new PausedProjectUsageError(projectId)
  }
}

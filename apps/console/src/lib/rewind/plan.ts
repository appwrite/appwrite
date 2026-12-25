import type { RewindChoices, RewindProject } from './types'

const STORAGE_KEY = 'rewind-2026-plan'

/** What someone picked before they created a project from Rewind. */
export interface RewindPlan extends Pick<RewindChoices, 'app' | 'framework'> {
  projectId: string
}

export function savePlan(plan: RewindPlan): void {
  try {
    localStorage.setItem(STORAGE_KEY, JSON.stringify(plan))
  } catch {
    // Without storage the plan lasts until the page is closed.
  }
}

export function readPlan(): RewindPlan | null {
  try {
    return JSON.parse(localStorage.getItem(STORAGE_KEY) ?? 'null')
  } catch {
    return null
  }
}

/** Still only a plan: created from Rewind, with nothing set up in it since. */
export const isOnlyPlanned = (project: RewindProject) =>
  project.products.length === 0 && readPlan()?.projectId === project.id

/**
 * How the Console names what the API returns about a generation, beyond the
 * labels in `generations.ts`: the way it ran, how its JSON ended, and the link
 * to its details.
 */

import type { AITextRepairStatus } from '@appwrite.io/console'
import type { AIGeneration } from '@/lib/ai/generations'
import { buildConsoleUrl } from '@/lib/utils/context-menu'

export type GenerationMode = 'async' | 'streamed' | 'sync'

/** English source copy; translated at render. */
export const AI_GENERATION_MODE_LABELS: Record<GenerationMode, string> = {
  async: 'Async',
  streamed: 'Streamed',
  sync: 'Sync',
}

/**
 * How a generation ran: in the background, streamed to the caller, or
 * answered in one response. The only place that reads `async` and `streamed`
 * for this, so a change of the API's fields changes one function.
 */
export function getGenerationMode(generation: AIGeneration): GenerationMode {
  if (generation.async) return 'async'
  if (generation.type === 'text' && generation.streamed) return 'streamed'
  return 'sync'
}

type RepairStatusBadge = {
  /** English source copy; translated at render. */
  label: string
  variant: 'success' | 'warning' | 'error' | 'outline'
}

const REPAIR_STATUS_BADGES: Record<AITextRepairStatus, RepairStatusBadge> = {
  notNeeded: { label: 'Not needed', variant: 'success' },
  repaired: { label: 'Repaired', variant: 'warning' },
  retried: { label: 'Retried', variant: 'warning' },
  failed: { label: 'Failed', variant: 'error' },
}

export function getRepairStatusBadge(status: string): RepairStatusBadge {
  return (
    REPAIR_STATUS_BADGES[status as AITextRepairStatus] ?? {
      label: status,
      variant: 'outline',
    }
  )
}

/** Console URL of the generations list with the details of one open. */
export function getGenerationConsoleUrl(
  projectId: string,
  generationId: string,
): string {
  return buildConsoleUrl(
    `/projects/${projectId}/ai/generations?generationId=${encodeURIComponent(generationId)}`,
  )
}

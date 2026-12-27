/**
 * Merge AI generation realtime events into React Query caches.
 *
 * The API publishes `generations.{generationId}.create` when a generation is
 * made, `.update` when an `async` one finishes, and `.delete`, each with the
 * generation as its response model. The payload is merged, never refetched:
 * the API logs a generation a moment after it answers, so a list read on the
 * event could still miss it.
 */

import type { QueryClient } from '@tanstack/react-query'
import type { AIGeneration } from '@/lib/ai/generations'
import {
  mergeAIGenerationIntoCache,
  removeAIGenerationFromCache,
} from '@/lib/react-query/hooks/ai'

const GENERATION_EVENT = /^generations\.([^.*]+)\.(create|update|delete)$/

export function isAIGenerationRealtimeSignal(events: string[]): boolean {
  return events.some((event) => event.startsWith('generations.'))
}

function isGeneration(
  payload: Record<string, unknown> | null,
  generationId: string,
): payload is AIGeneration & Record<string, unknown> {
  return (
    payload !== null &&
    payload.$id === generationId &&
    typeof payload.type === 'string' &&
    typeof payload.status === 'string'
  )
}

export function handleAIGenerationRealtimeEvents(
  queryClient: QueryClient,
  projectId: string,
  events: string[],
  payload: Record<string, unknown> | null,
): void {
  for (const event of events) {
    const match = GENERATION_EVENT.exec(event)
    if (!match) continue
    const [, generationId, action] = match
    if (action === 'delete') {
      removeAIGenerationFromCache(queryClient, projectId, generationId)
    } else if (isGeneration(payload, generationId)) {
      mergeAIGenerationIntoCache(queryClient, projectId, payload)
    }
    // The first event is the one that happened; the rest name it with wildcards.
    return
  }
}

/**
 * Links to the generations list with filters already set, and from a failed
 * generation to what fixes it.
 */

import type { DateRange } from 'react-day-picker'
import { APPWRITE_PROVIDER_ID, joinModel, splitModel } from '@/lib/ai/providers'
import {
  buildFilterQueryString,
  mapToQueryParam,
  type CompactFilterKey,
} from '@/lib/table-filters'

/** Generations the guardrail found something in. */
export const guardrailFilter = (guardrailId: string): CompactFilterKey => ({
  c: 'guardrailIds',
  o: 'contains',
  v: guardrailId,
})

/** Generations created with the API key. */
export const apiKeyFilter = (keyId: string): CompactFilterKey => ({
  c: 'apiKeyId',
  o: 'equal',
  v: keyId,
})

/** Generations of every model of the provider: a model starts with its ID. */
export const providerFilter = (providerId: string): CompactFilterKey => ({
  c: 'model',
  o: 'startsWith',
  v: joinModel(providerId, ''),
})

/**
 * Generations of one model, as `<providerId>/<model>`. A project's own
 * provider can answer by a longer name than the one asked for, such as a
 * dated version, and that is the name the generation keeps.
 */
export const modelFilter = (model: string): CompactFilterKey => ({
  c: 'model',
  o:
    splitModel(model).providerId === APPWRITE_PROVIDER_ID
      ? 'equal'
      : 'startsWith',
  v: model,
})

/** Generations created in the period. Null for a period without both ends. */
export function periodFilter(
  dateRange: DateRange | undefined,
): CompactFilterKey | null {
  if (!dateRange?.from || !dateRange.to) return null
  return {
    c: '$createdAt',
    o: 'between',
    v: `${dateRange.from.toISOString()},${dateRange.to.toISOString()}`,
  }
}

export function getGenerationsLinkProps(
  projectId: string,
  filters: CompactFilterKey[],
) {
  const query = mapToQueryParam(
    new Map(
      filters.map((key) => [key, buildFilterQueryString(key.o, key.c, key.v)]),
    ),
  )
  return {
    to: '/projects/$projectId/ai/generations' as const,
    params: { projectId },
    search: query ? { query } : undefined,
  }
}

export type GenerationErrorFix =
  | { kind: 'guardrail'; guardrailId: string }
  | { kind: 'dataPolicy' }
  | { kind: 'provider'; providerId: string }

/** What in the project decides whether the request fails again. */
export function getGenerationErrorFix(failed: {
  error: string | null | undefined
  /** As `<providerId>/<model>`. */
  model: string
  guardrailIds?: string[]
}): GenerationErrorFix | null {
  switch (failed.error) {
    case 'ai_guardrail_blocked': {
      // In the order they ran, and the one that blocks ends the request.
      const guardrailId = failed.guardrailIds?.at(-1)
      return guardrailId ? { kind: 'guardrail', guardrailId } : null
    }
    case 'ai_data_policy_blocked':
      return { kind: 'dataPolicy' }
    case 'ai_provider_key_invalid':
    case 'ai_provider_disabled':
    case 'ai_provider_model_not_allowed': {
      const { providerId } = splitModel(failed.model)
      // `appwrite` has no settings.
      return providerId === APPWRITE_PROVIDER_ID
        ? null
        : { kind: 'provider', providerId }
    }
    default:
      return null
  }
}

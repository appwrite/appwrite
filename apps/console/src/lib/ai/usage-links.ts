/**
 * Links to the AI usage page with filters already set. AI usage events carry
 * the model as sent, `<providerId>/<model>`, as their resource ID.
 */

import { joinModel } from '@/lib/ai/providers'
import {
  buildFilterQueryString,
  mapToQueryParam,
  type CompactFilterKey,
} from '@/lib/table-filters'

/** Usage of every model of the provider: a model starts with its ID. */
export const providerUsageFilter = (providerId: string): CompactFilterKey => ({
  c: 'resourceId',
  o: 'startsWith',
  v: joinModel(providerId, ''),
})

/** Usage of one model, as `<providerId>/<model>`. */
export const modelUsageFilter = (model: string): CompactFilterKey => ({
  c: 'resourceId',
  o: 'equal',
  v: model,
})

export function getAIUsageLinkProps(
  projectId: string,
  filters: CompactFilterKey[],
) {
  const query = mapToQueryParam(
    new Map(
      filters.map((key) => [key, buildFilterQueryString(key.o, key.c, key.v)]),
    ),
  )
  return {
    to: '/projects/$projectId/usage/$categoryId' as const,
    params: { projectId, categoryId: 'ai' },
    search: query ? { query } : undefined,
  }
}

/**
 * Predefined filter columns for the models of an AI provider.
 * Attributes match the server's `Queries\AIModels::ALLOWED_ATTRIBUTES`.
 */

import { AI_REGIONS } from '@/lib/ai/providers'
import { buildFilterQueryString } from '../operators'
import type { FilterColumn, FilterMap } from '../types'

export const aiModelsFilterColumns: FilterColumn[] = [
  { id: '$id', title: 'Model', type: 'string' },
  { id: 'contextTokens', title: 'Context window', type: 'integer' },
  { id: 'maxOutputTokens', title: 'Max output', type: 'integer' },
  // An array: the API finds the models it contains a parameter in.
  {
    id: 'supportedParameters',
    title: 'Supported parameter',
    type: 'string',
    allowedOperators: ['contains'],
  },
  { id: 'retention', title: 'Keeps data', type: 'boolean' },
  { id: 'training', title: 'May train on data', type: 'boolean' },
  {
    id: 'region',
    title: 'Region',
    type: 'enum',
    format: 'enum',
    elements: AI_REGIONS.map((region) => ({
      value: region.id,
      label: region.label,
    })),
    // A model may not declare one.
    optional: true,
  },
]

/**
 * A model's ID as the API knows it: `<provider>/<model>`, as the Console
 * shows it, loses the provider prefix.
 */
export function toAIModelId(value: string, providerId: string): string {
  const prefix = `${providerId}/`
  return value.startsWith(prefix) ? value.slice(prefix.length) : value
}

/**
 * Queries for a provider's models filters. Models are shown as
 * `<provider>/<model>`, but the API matches the model ID alone, so a model
 * filter drops that prefix.
 */
export function getAIModelsFilterQueries(
  filterMap: FilterMap,
  providerId: string,
): string[] | undefined {
  if (filterMap.size === 0) return undefined
  const strip = (value: string) => toAIModelId(value, providerId)
  return Array.from(filterMap.keys(), ({ c, o, v }) => {
    if (c !== '$id') return buildFilterQueryString(o, c, v)
    const value =
      typeof v === 'string' ? strip(v) : Array.isArray(v) ? v.map(strip) : v
    return buildFilterQueryString(o, c, value)
  })
}

import { describe, expect, test } from 'bun:test'
import {
  getAIUsageLinkProps,
  modelUsageFilter,
  providerUsageFilter,
} from '@/lib/ai/usage-links'
import { queryParamToMap } from '@/lib/table-filters'
import { getUsageFilterQueriesForSurface } from '@/lib/usage/usage-filter-queries'

/** What the AI usage page sends to usage.listEvents for a link. */
const eventQueries = (link: ReturnType<typeof getAIUsageLinkProps>) =>
  (
    getUsageFilterQueriesForSurface(
      queryParamToMap(link.search?.query ?? null),
      'ai',
      'events',
    ) ?? []
  ).map((query) => JSON.parse(query))

describe('links to the AI usage page', () => {
  test('opens the AI category', () => {
    const link = getAIUsageLinkProps('deskpass', [])
    expect(link.to).toBe('/projects/$projectId/usage/$categoryId')
    expect(link.params).toEqual({ projectId: 'deskpass', categoryId: 'ai' })
    expect(link.search).toBeUndefined()
  })

  test("a provider's usage is every model that starts with its ID", () => {
    expect(
      eventQueries(
        getAIUsageLinkProps('deskpass', [providerUsageFilter('openai')]),
      ),
    ).toEqual([
      { method: 'startsWith', attribute: 'resourceId', values: ['openai/'] },
    ])
  })

  test("a model's usage is the model as sent", () => {
    expect(
      eventQueries(
        getAIUsageLinkProps('deskpass', [
          modelUsageFilter('openrouter/anthropic/claude-sonnet-5.5'),
        ]),
      ),
    ).toEqual([
      {
        method: 'equal',
        attribute: 'resourceId',
        values: ['openrouter/anthropic/claude-sonnet-5.5'],
      },
    ])
  })
})

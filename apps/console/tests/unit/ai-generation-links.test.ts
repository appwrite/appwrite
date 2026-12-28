import { describe, expect, test } from 'bun:test'
import {
  apiKeyFilter,
  getGenerationErrorFix,
  getGenerationsLinkProps,
  guardrailFilter,
  modelFilter,
  periodFilter,
  providerFilter,
} from '@/lib/ai/generation-links'
import {
  aiGenerationsFilterColumns,
  queryParamToMap,
} from '@/lib/table-filters'
import { getOperatorsForColumn } from '@/lib/table-filters/operators'

/** The queries the generations list sends for a link. */
const queries = (link: ReturnType<typeof getGenerationsLinkProps>) =>
  [...queryParamToMap(link.search?.query).values()].map((query) =>
    JSON.parse(query),
  )

const period = {
  from: new Date('2026-12-16T09:00:00.000Z'),
  to: new Date('2026-12-17T09:00:00.000Z'),
}

describe('links to the generations list', () => {
  test('the list reads back the filters of the link', () => {
    const link = getGenerationsLinkProps('deskpass', [
      guardrailFilter('no-secrets'),
      apiKeyFilter('key-backend'),
      providerFilter('openai'),
      periodFilter(period)!,
    ])
    expect(link.to).toBe('/projects/$projectId/ai/generations')
    expect(link.params).toEqual({ projectId: 'deskpass' })
    expect(queries(link)).toEqual([
      {
        method: 'contains',
        attribute: 'guardrailIds',
        values: ['no-secrets'],
      },
      { method: 'equal', attribute: 'apiKeyId', values: ['key-backend'] },
      { method: 'startsWith', attribute: 'model', values: ['openai/'] },
      {
        method: 'between',
        attribute: '$createdAt',
        values: ['2026-12-16T09:00:00.000Z', '2026-12-17T09:00:00.000Z'],
      },
    ])
  })

  test('no filter leaves the URL clean', () => {
    expect(getGenerationsLinkProps('deskpass', []).search).toBeUndefined()
    expect(periodFilter(undefined)).toBeNull()
    expect(periodFilter({ from: period.from })).toBeNull()
  })

  test('an own provider can answer by a longer name of the model', () => {
    expect(modelFilter('appwrite/gpt-5.2')).toEqual({
      c: 'model',
      o: 'equal',
      v: 'appwrite/gpt-5.2',
    })
    // OpenRouter's models have slashes of their own.
    expect(modelFilter('openrouter/anthropic/claude-sonnet-5.5')).toEqual({
      c: 'model',
      o: 'startsWith',
      v: 'openrouter/anthropic/claude-sonnet-5.5',
    })
  })

  test('every filter is one the Filters popover can edit', () => {
    for (const filter of [
      guardrailFilter('a'),
      apiKeyFilter('a'),
      providerFilter('a'),
      modelFilter('appwrite/a'),
      periodFilter(period)!,
    ]) {
      const column = aiGenerationsFilterColumns.find(
        ({ id }) => id === filter.c,
      )!
      expect(getOperatorsForColumn(column).map(({ key }) => key)).toContain(
        filter.o,
      )
    }
  })
})

describe('what fixes a failed generation', () => {
  const model = 'openai/gpt-6.1-terra'

  test('the last guardrail that found something is the one that blocked', () => {
    const error = 'ai_guardrail_blocked'
    expect(
      getGenerationErrorFix({
        error,
        model,
        guardrailIds: ['customer-data', 'no-secrets'],
      }),
    ).toEqual({ kind: 'guardrail', guardrailId: 'no-secrets' })
    expect(getGenerationErrorFix({ error, model })).toBeNull()
  })

  test('the data policy, and the settings of an own provider', () => {
    expect(
      getGenerationErrorFix({ error: 'ai_data_policy_blocked', model }),
    ).toEqual({ kind: 'dataPolicy' })
    for (const error of [
      'ai_provider_key_invalid',
      'ai_provider_disabled',
      'ai_provider_model_not_allowed',
    ]) {
      expect(getGenerationErrorFix({ error, model })).toEqual({
        kind: 'provider',
        providerId: 'openai',
      })
      expect(
        getGenerationErrorFix({ error, model: 'appwrite/gpt-5.2' }),
      ).toBeNull()
    }
  })

  test('nothing in the project fixes the rest', () => {
    for (const error of [
      '',
      null,
      'ai_provider_rate_limited',
      'ai_generation_canceled',
      'ai_provider_not_found',
    ]) {
      expect(getGenerationErrorFix({ error, model })).toBeNull()
    }
  })
})

import { describe, expect, test } from 'bun:test'
import {
  aiModelsFilterColumns,
  getAIModelsFilterQueries,
  getOperatorsForColumn,
  mapToQueryParam,
  queryParamToMap,
  toAIModelId,
  type CompactFilterKey,
} from '@/lib/table-filters'

const filterMap = (keys: CompactFilterKey[]) =>
  queryParamToMap(
    decodeURIComponent(mapToQueryParam(new Map(keys.map((key) => [key, ''])))),
  )

describe('getAIModelsFilterQueries', () => {
  test('sends no queries without filters', () => {
    expect(getAIModelsFilterQueries(new Map(), 'openai')).toBeUndefined()
  })

  test('drops the provider prefix from a model filter', () => {
    const [query] = getAIModelsFilterQueries(
      filterMap([{ c: '$id', o: 'startsWith', v: 'openai/gpt-5' }]),
      'openai',
    )!
    expect(JSON.parse(query)).toEqual({
      method: 'startsWith',
      attribute: '$id',
      values: ['gpt-5'],
    })
  })

  test('keeps a model filter without the prefix', () => {
    const [query] = getAIModelsFilterQueries(
      filterMap([{ c: '$id', o: 'equal', v: 'gpt-5' }]),
      'openai',
    )!
    expect(JSON.parse(query).values).toEqual(['gpt-5'])
  })

  test('leaves other columns alone', () => {
    const [query] = getAIModelsFilterQueries(
      filterMap([{ c: 'supportedParameters', o: 'contains', v: 'openai/x' }]),
      'openai',
    )!
    expect(JSON.parse(query)).toMatchObject({
      attribute: 'supportedParameters',
      values: ['openai/x'],
    })
  })
})

describe('types filter', () => {
  const types = aiModelsFilterColumns.find((column) => column.id === 'types')!

  test('offers only contains, as a model can have more than one type', () => {
    expect(
      getOperatorsForColumn(types).map((operator) => operator.key),
    ).toEqual(['contains'])
  })

  test('sends the type the models contain', () => {
    const [query] = getAIModelsFilterQueries(
      filterMap([{ c: 'types', o: 'contains', v: 'image' }]),
      'appwrite',
    )!
    expect(JSON.parse(query)).toEqual({
      method: 'contains',
      attribute: 'types',
      values: ['image'],
    })
  })

  test('leaves other enum columns without contains', () => {
    const region = aiModelsFilterColumns.find(
      (column) => column.id === 'region',
    )!
    expect(
      getOperatorsForColumn(region).map((operator) => operator.key),
    ).not.toContain('contains')
  })
})

describe('toAIModelId', () => {
  test('drops only the prefix of the provider', () => {
    expect(toAIModelId('appwrite/mock', 'appwrite')).toBe('mock')
    expect(toAIModelId('mock', 'appwrite')).toBe('mock')
    expect(toAIModelId('openai/gpt-5', 'appwrite')).toBe('openai/gpt-5')
    expect(toAIModelId('appwrite/', 'appwrite')).toBe('')
  })
})

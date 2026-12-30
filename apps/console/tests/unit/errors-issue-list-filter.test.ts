import { describe, expect, test } from 'bun:test'
import { issueListFilter } from '@/lib/react-query/hooks/errors'
import { mapToQueryParam, type CompactFilterKey } from '@/lib/table-filters'

const query = (entries: [CompactFilterKey, string][]) =>
  decodeURIComponent(mapToQueryParam(new Map(entries)))

describe('issueListFilter', () => {
  test('opens on the newest-seen unresolved issues', () => {
    const filter = issueListFilter({})
    expect(filter.sort).toBe('lastSeen')
    expect(filter.order).toBe('desc')
    expect(filter.queries?.map((query) => JSON.parse(query))).toEqual([
      { method: 'equal', attribute: 'status', values: ['unresolved'] },
    ])
  })

  test('sends no status filter once the filters are cleared', () => {
    expect(issueListFilter({ query: '[]' }).queries).toBeUndefined()
  })

  test('sends the environment as its own parameter, not as a query', () => {
    const status =
      '{"method":"equal","attribute":"status","values":["resolved"]}'
    const filter = issueListFilter({
      query: query([
        [{ c: 'environment', o: 'equal', v: 'production' }, 'ignored'],
        [{ c: 'status', o: 'equal', v: 'resolved' }, status],
      ]),
    })
    expect(filter.environment).toBe('production')
    expect(filter.queries).toEqual([status])
  })

  test('trims the search and drops a blank one', () => {
    expect(issueListFilter({ search: '  timeout  ' }).search).toBe('timeout')
    expect(issueListFilter({ search: '   ' }).search).toBeUndefined()
  })

  test('keeps a sort the API orders by', () => {
    const filter = issueListFilter({ sort: 'count_asc' })
    expect(filter.sort).toBe('count')
    expect(filter.order).toBe('asc')
  })

  test('falls back to last seen for a field the API does not order by', () => {
    expect(issueListFilter({ sort: 'title_asc' }).sort).toBe('lastSeen')
  })
})

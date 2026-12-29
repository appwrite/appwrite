import { describe, expect, test } from 'bun:test'
import { issueListFilter } from '@/lib/react-query/hooks/errors'
import { mapToQueryParam, type CompactFilterKey } from '@/lib/table-filters'

const query = (entries: [CompactFilterKey, string][]) =>
  decodeURIComponent(mapToQueryParam(new Map(entries)))

describe('issueListFilter', () => {
  test('defaults to the newest-seen issues, unfiltered', () => {
    expect(issueListFilter({})).toEqual({
      search: undefined,
      queries: undefined,
      environment: undefined,
      sort: 'lastSeen',
      order: 'desc',
    })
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

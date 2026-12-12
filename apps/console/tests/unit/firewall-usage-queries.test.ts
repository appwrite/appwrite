import { describe, expect, test } from 'bun:test'
import type { FirewallConditionDraft } from '@/lib/firewall/conditions'
import {
  buildFirewallConditionUsageQueries,
  countUnestimableFirewallConditions,
  exceedsFirewallUsageConditionLimit,
} from '@/lib/firewall/usage'

function draft(
  attribute: FirewallConditionDraft['attribute'],
  operator: FirewallConditionDraft['operator'],
  value: string,
): FirewallConditionDraft {
  return { id: `${attribute}-${operator}`, attribute, operator, value }
}

function parsed(queries: string[]) {
  return queries.map((query) => JSON.parse(query))
}

describe('traffic preview for conditions with several values', () => {
  test('equal filters on any of the values', () => {
    const queries = buildFirewallConditionUsageQueries([
      draft('path', 'equal', '/v1/account\n/v1/teams'),
    ])

    expect(parsed(queries)).toEqual([
      {
        method: 'equal',
        attribute: 'path',
        values: ['/v1/account', '/v1/teams'],
      },
    ])
  })

  test('not equal excludes every value, one filter each', () => {
    const queries = buildFirewallConditionUsageQueries([
      draft('path', 'notEqual', '/v1/account\n/v1/teams'),
    ])

    expect(parsed(queries)).toEqual([
      { method: 'notEqual', attribute: 'path', values: ['/v1/account'] },
      { method: 'notEqual', attribute: 'path', values: ['/v1/teams'] },
    ])
  })

  test('contains any of several values is left out and counted as unestimable', () => {
    const conditions = [
      draft('path', 'contains', 'admin\nlogin'),
      draft('path', 'startsWith', '/v1'),
    ]

    expect(parsed(buildFirewallConditionUsageQueries(conditions))).toEqual([
      { method: 'startsWith', attribute: 'path', values: ['/v1'] },
    ])
    expect(countUnestimableFirewallConditions(conditions)).toBe(1)
  })

  test('a single value still sends one filter', () => {
    expect(
      parsed(
        buildFirewallConditionUsageQueries([
          draft('path', 'contains', 'admin'),
        ]),
      ),
    ).toEqual([{ method: 'contains', attribute: 'path', values: ['admin'] }])
  })

  test('the query limit counts each value of a not-equal condition', () => {
    const nineValues = Array.from({ length: 9 }, (_, i) => `/v1/p${i}`).join(
      '\n',
    )

    expect(
      exceedsFirewallUsageConditionLimit([
        draft('path', 'notEqual', nineValues),
      ]),
    ).toBe(true)
    expect(
      exceedsFirewallUsageConditionLimit([draft('path', 'equal', nineValues)]),
    ).toBe(false)
  })
})

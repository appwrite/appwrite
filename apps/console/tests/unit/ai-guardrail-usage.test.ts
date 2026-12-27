import { describe, expect, test } from 'bun:test'
import { getUsedKinds, isUsageComplete } from '@/lib/ai/guardrail-usage'

const none = { total: 0, items: [] }
const one = { total: 1, items: [{ $id: 'backend', name: 'Backend' }] }

describe('guardrail usage', () => {
  test('lists the kinds that use the guardrail, in a fixed order', () => {
    expect(getUsedKinds({ sites: one, functions: none, apiKeys: one })).toEqual(
      ['apiKeys', 'sites'],
    )
    expect(getUsedKinds({})).toEqual([])
  })

  test('is complete only when every kind is known', () => {
    expect(
      isUsageComplete({ apiKeys: none, functions: none, sites: none }),
    ).toBe(true)
    expect(isUsageComplete({ apiKeys: none, sites: none })).toBe(false)
    expect(isUsageComplete({})).toBe(false)
  })
})

import { describe, expect, test } from 'bun:test'
import {
  AI_COST_EVENT_METRIC,
  getAICostPerRequest,
  getAIModelSpend,
} from '@/lib/usage/ai-usage'
import {
  createUsageChartAxisTickFormatter,
  formatUsd,
} from '@/lib/usage/format-metric'

const item = (label: string, count: number) => ({ id: label, label, count })

describe('AI cost', () => {
  test('reads the metric the AI service records costs as', () => {
    expect(AI_COST_EVENT_METRIC).toBe('ai.cost')
  })

  test('formats amounts far below a cent, and never as nothing', () => {
    expect(formatUsd(0)).toBe('$0')
    expect(formatUsd(0.00000004)).toBe('$0.00000004')
    expect(formatUsd(0.0000000001)).toBe('<$0.000000001')
    expect(formatUsd(0.000412)).toBe('$0.000412')
    expect(formatUsd(0.0123456)).toBe('$0.0123')
    expect(formatUsd(0.5)).toBe('$0.50')
    expect(formatUsd(0.264)).toBe('$0.264')
    // Rounds up to a dollar, with a dollar's decimals.
    expect(formatUsd(0.9996)).toBe('$1.00')
    expect(formatUsd(1234.5)).toBe('$1,234.50')
  })

  test('keeps the decimals of an axis alike', () => {
    const ticks = (max: number, values: number[]) =>
      values.map(createUsageChartAxisTickFormatter('usd', max))
    expect(ticks(0.0004, [0, 0.0001, 0.0004])).toEqual([
      '$0',
      '$0.00010',
      '$0.00040',
    ])
    expect(ticks(2, [0, 0.5, 2])).toEqual(['$0', '$0.50', '$2.00'])
    expect(ticks(40, [0, 10, 40])).toEqual(['$0', '$10', '$40'])
    expect(ticks(4000, [0, 1000, 4000])).toEqual(['$0', '$1K', '$4K'])
  })

  test('orders models by cost, those without one last by requests', () => {
    const models = getAIModelSpend(
      [item('openai/a', 90), item('openai/b', 95), item('appwrite/c', 10)],
      [item('appwrite/d', 2), item('appwrite/c', 3)],
    )
    expect(
      models.map(({ label, cost, requests }) => [label, cost, requests]),
    ).toEqual([
      ['appwrite/c', 3, 10],
      ['appwrite/d', 2, 0],
      ['openai/b', null, 95],
      ['openai/a', null, 90],
    ])
    // Only the model with both a cost and requests.
    expect(getAICostPerRequest(models)).toBe(0.3)
    expect(getAICostPerRequest([])).toBeNull()
  })
})

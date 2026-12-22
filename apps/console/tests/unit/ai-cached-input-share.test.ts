import { describe, expect, test } from 'bun:test'
import {
  AI_CACHED_INPUT_TOKENS_EVENT_METRIC,
  formatAICachedInputShare,
  getAICachedInputShare,
} from '@/lib/usage/ai-usage'

describe('cached input share', () => {
  test('reads the metric the AI service records cached input tokens as', () => {
    expect(AI_CACHED_INPUT_TOKENS_EVENT_METRIC).toBe('ai.tokens.input.cached')
  })

  test('is the cached part of the input, not of input and cached together', () => {
    expect(getAICachedInputShare(7_360, 18_400)).toBe(0.4)
    expect(getAICachedInputShare(0, 18_400)).toBe(0)
    expect(getAICachedInputShare(18_400, 18_400)).toBe(1)
  })

  test('has no share without input tokens', () => {
    expect(getAICachedInputShare(0, 0)).toBeNull()
    expect(getAICachedInputShare(12, 0)).toBeNull()
  })

  test('stays between 0 and 1 when the sums disagree', () => {
    // The two metrics are separate series: a bucket at the edge of the
    // range can hold the cached tokens of a request whose input fell outside.
    expect(getAICachedInputShare(120, 100)).toBe(1)
    expect(getAICachedInputShare(-5, 100)).toBe(0)
  })

  test('formats as a whole percentage', () => {
    expect(formatAICachedInputShare(0.4)).toBe('40%')
    expect(formatAICachedInputShare(0.426)).toBe('43%')
    expect(formatAICachedInputShare(0)).toBe('0%')
    expect(formatAICachedInputShare(1)).toBe('100%')
  })

  test('never rounds some caching to none or all', () => {
    expect(formatAICachedInputShare(0.001)).toBe('<1%')
    expect(formatAICachedInputShare(0.999)).toBe('>99%')
    expect(formatAICachedInputShare(0.005)).toBe('1%')
  })
})

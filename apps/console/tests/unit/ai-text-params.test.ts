import { expect, test } from 'bun:test'
import {
  buildTextParams,
  getInitialTextParamValues,
} from '../../src/lib/ai/text-params'

test('selects and checkboxes start on their defaults, which are not sent', () => {
  const values = getInitialTextParamValues()
  expect(values.toolChoice).toBe('auto')
  expect(values.format).toBe('text')
  expect(values.parallelToolCalls).toBe('true')
  expect(values.logprobs).toBe('false')
  expect(buildTextParams(values)).toEqual({ params: {}, errors: {} })
})

test('a select or a checkbox moved off its default is sent', () => {
  const values = {
    ...getInitialTextParamValues(),
    verbosity: 'high',
    format: 'json',
    parallelToolCalls: 'false',
    logprobs: 'true',
  }
  expect(buildTextParams(values).params as Record<string, unknown>).toEqual({
    verbosity: 'high',
    format: 'json',
    parallelToolCalls: false,
    logprobs: true,
  })
})

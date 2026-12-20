import { describe, expect, test } from 'bun:test'
import {
  AIGuardrailAction,
  AIGuardrailPersonalDataType,
  AIGuardrailTarget,
  AIGuardrailType,
  type Models,
} from '@appwrite.io/console'
import {
  AI_GUARDRAIL_ACTIONS,
  AI_GUARDRAIL_LIST_FIELDS,
  AI_GUARDRAIL_TARGETS,
  AI_GUARDRAIL_TYPES,
  AI_PERSONAL_DATA_TYPES,
  getAIGuardrailChanges,
  getAIGuardrailValues,
  isAIGuardrailComplete,
  isSameList,
  refusesStreams,
} from '@/lib/ai/guardrails'
import { isValidCustomId } from '@/lib/ai/param-validation'

const guardrail: Models.AiGuardrail = {
  $id: 'customer-data',
  $createdAt: '',
  $updatedAt: '',
  name: 'Customer data',
  type: AIGuardrailType.PersonalData,
  action: AIGuardrailAction.Redact,
  targets: [AIGuardrailTarget.Input, AIGuardrailTarget.Output],
  personalDataTypes: [
    AIGuardrailPersonalDataType.Email,
    AIGuardrailPersonalDataType.Phone,
  ],
  regexPatterns: [],
  wordsList: [],
}

const sorted = (values: string[]) => [...values].sort()

describe('what the API offers', () => {
  test('every type, action, target and personal data type is listed', () => {
    const ids = (items: { id: string }[]) => sorted(items.map((i) => i.id))
    expect(ids(AI_GUARDRAIL_TYPES)).toEqual(
      sorted(Object.values(AIGuardrailType)),
    )
    expect(ids(AI_GUARDRAIL_ACTIONS)).toEqual(
      sorted(Object.values(AIGuardrailAction)),
    )
    expect(ids(AI_GUARDRAIL_TARGETS)).toEqual(
      sorted(Object.values(AIGuardrailTarget)),
    )
    expect(ids(AI_PERSONAL_DATA_TYPES)).toEqual(
      sorted(Object.values(AIGuardrailPersonalDataType)),
    )
    expect(sorted(Object.keys(AI_GUARDRAIL_LIST_FIELDS))).toEqual(
      sorted(Object.values(AIGuardrailType)),
    )
  })
})

describe('isAIGuardrailComplete', () => {
  const values = getAIGuardrailValues(null)

  test('a new guardrail checks the input and has no action', () => {
    expect(values.targets).toEqual([AIGuardrailTarget.Input])
    expect(values.action).toBeNull()
  })

  test('needs a name, an action, a target and the list of its type', () => {
    const complete = { ...values, name: 'A', action: AIGuardrailAction.Flag }
    const { Secrets, Regex, Words } = AIGuardrailType
    expect(isAIGuardrailComplete(Secrets, complete)).toBe(true)
    expect(isAIGuardrailComplete(Secrets, { ...complete, name: ' ' })).toBe(
      false,
    )
    expect(isAIGuardrailComplete(Secrets, { ...complete, action: null })).toBe(
      false,
    )
    expect(isAIGuardrailComplete(Secrets, { ...complete, targets: [] })).toBe(
      false,
    )
    expect(isAIGuardrailComplete(Words, complete)).toBe(false)
    // The list of another type does not count.
    const words = { ...complete, wordsList: ['Globex'] }
    expect(isAIGuardrailComplete(Regex, words)).toBe(false)
    expect(isAIGuardrailComplete(Words, words)).toBe(true)
  })
})

describe('getAIGuardrailChanges', () => {
  test('is empty for what is saved, in any order', () => {
    const values = getAIGuardrailValues(guardrail)
    expect(getAIGuardrailChanges(guardrail, values)).toEqual({})
    expect(
      getAIGuardrailChanges(guardrail, {
        ...values,
        name: ' Customer data ',
        targets: [...values.targets].reverse(),
        personalDataTypes: [...values.personalDataTypes].reverse(),
      }),
    ).toEqual({})
  })

  test('has only what changed, and only the list of the type', () => {
    expect(
      getAIGuardrailChanges(guardrail, {
        ...getAIGuardrailValues(guardrail),
        action: AIGuardrailAction.Block,
        personalDataTypes: [AIGuardrailPersonalDataType.Iban],
        wordsList: ['Globex'],
      }),
    ).toEqual({
      action: AIGuardrailAction.Block,
      personalDataTypes: [AIGuardrailPersonalDataType.Iban],
    })
  })
})

test('a stream is refused when the answer is redacted or blocked', () => {
  const { Input, Output } = AIGuardrailTarget
  expect(refusesStreams(guardrail)).toBe(true)
  expect(refusesStreams({ action: 'block', targets: [Output] })).toBe(true)
  expect(refusesStreams({ action: 'block', targets: [Input] })).toBe(false)
  expect(refusesStreams({ action: 'flag', targets: [Input, Output] })).toBe(
    false,
  )
})

test('the order of guardrails matters', () => {
  expect(isSameList(['a', 'b'], ['a', 'b'])).toBe(true)
  expect(isSameList(['a', 'b'], ['b', 'a'])).toBe(false)
  expect(isSameList(['a'], ['a', 'b'])).toBe(false)
})

test('custom IDs follow the rules of the API', () => {
  expect(isValidCustomId(undefined)).toBe(true)
  expect(isValidCustomId('customer-data.v2_1')).toBe(true)
  expect(isValidCustomId('-data')).toBe(false)
  expect(isValidCustomId('customer data')).toBe(false)
  expect(isValidCustomId('a'.repeat(37))).toBe(false)
})

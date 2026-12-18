/**
 * The optional params of `createTextGeneration`, as the create generation
 * drawer lists them under "Advanced": one entry per param, with the kind of
 * field it is and the limits of the API's own validator. The drawer renders
 * its fields from this list and sends only the params that were filled in.
 */

import {
  AIReasoningEffort,
  AITextFormat,
  AITextToolChoice,
  AITextVerbosity,
} from '@appwrite.io/console'
import {
  AI_PARAM_LIMITS,
  AI_REASONING_EFFORTS,
  AI_TEXT_FORMATS,
  AI_TEXT_TOOL_CHOICES,
  AI_TEXT_VERBOSITIES,
  type AIMethodParams,
} from '@/lib/ai/generations'
import { AI_SCHEMA_SAMPLES, type JsonSample } from '@/lib/ai/json-samples'
import {
  parseJsonObjectArrayParam,
  parseJsonObjectParam,
  parseNumberParam,
  type AIParamError,
} from '@/lib/ai/param-validation'

/** Every param but the ones the form has fields of their own for. */
export type AITextParamKey = Exclude<
  keyof AIMethodParams<'createTextGeneration'>,
  'model' | 'messages' | 'async'
>

export type AITextParamGroup =
  | 'output'
  | 'sampling'
  | 'reasoning'
  | 'structured'
  | 'tools'
  | 'logprobs'
  | 'safety'

type AITextParamBase = {
  key: AITextParamKey
  group: AITextParamGroup
  /** English source copy; translated at render. */
  label: string
  /** English source copy; translated at render. */
  hint?: string
}

export type AITextParamField =
  | (AITextParamBase & {
      kind: 'number'
      min: number
      max?: number
      step: number
      /** The API takes whole numbers only. */
      integer: boolean
    })
  /**
   * One of the API's values. It starts on `default`, the API's own or the one
   * most models have, and is sent only once it is changed.
   */
  | (AITextParamBase & {
      kind: 'enum'
      options: readonly string[]
      default: string
    })
  /** A checkbox that starts as `default` and is sent only once it is changed. */
  | (AITextParamBase & { kind: 'boolean'; default: boolean })
  | (AITextParamBase & { kind: 'tags'; maxItems: number; maxLength: number })
  | (AITextParamBase & {
      kind: 'json'
      shape: 'object' | 'array'
      /** An example of the JSON, as the API's docs have it. Not translated. */
      placeholder: string
      /** JSON the field can be filled with in one click. */
      samples?: JsonSample[]
    })
  | (AITextParamBase & { kind: 'text'; maxLength: number })

/** English source copy; translated at render. */
export const AI_TEXT_PARAM_GROUPS: { id: AITextParamGroup; label: string }[] = [
  { id: 'output', label: 'Output' },
  { id: 'sampling', label: 'Sampling' },
  { id: 'reasoning', label: 'Reasoning' },
  { id: 'structured', label: 'Structured output' },
  { id: 'tools', label: 'Tools' },
  { id: 'logprobs', label: 'Log probabilities' },
  { id: 'safety', label: 'Safety' },
]

/** The same on every route that generates, so the media forms show it too. */
export const AI_SAFETY_IDENTIFIER_PARAM: AITextParamField = {
  key: 'safetyIdentifier',
  group: 'safety',
  label: 'Safety identifier',
  hint: "ID of the end user the generation is for. The model's provider gets only a hash of it.",
  kind: 'text',
  maxLength: AI_PARAM_LIMITS.safetyIdentifier.maxLength,
}

export const AI_TEXT_PARAM_FIELDS: AITextParamField[] = [
  {
    key: 'maxOutputTokens',
    group: 'output',
    label: 'Max output tokens',
    kind: 'number',
    ...AI_PARAM_LIMITS.maxOutputTokens,
    integer: true,
  },
  {
    key: 'verbosity',
    group: 'output',
    label: 'Verbosity',
    kind: 'enum',
    options: AI_TEXT_VERBOSITIES,
    default: AITextVerbosity.Medium,
  },
  {
    key: 'stop',
    group: 'output',
    label: 'Stop sequences',
    hint: 'The answer ends before the first stop sequence the model would write.',
    kind: 'tags',
    ...AI_PARAM_LIMITS.stop,
  },
  {
    key: 'temperature',
    group: 'sampling',
    label: 'Temperature',
    kind: 'number',
    ...AI_PARAM_LIMITS.temperature,
    integer: false,
  },
  {
    key: 'topP',
    group: 'sampling',
    label: 'Top P',
    kind: 'number',
    ...AI_PARAM_LIMITS.topP,
    integer: false,
  },
  {
    key: 'topK',
    group: 'sampling',
    label: 'Top K',
    kind: 'number',
    ...AI_PARAM_LIMITS.topK,
    integer: true,
  },
  {
    key: 'minP',
    group: 'sampling',
    label: 'Min P',
    kind: 'number',
    ...AI_PARAM_LIMITS.minP,
    integer: false,
  },
  {
    key: 'topA',
    group: 'sampling',
    label: 'Top A',
    kind: 'number',
    ...AI_PARAM_LIMITS.topA,
    integer: false,
  },
  {
    key: 'frequencyPenalty',
    group: 'sampling',
    label: 'Frequency penalty',
    kind: 'number',
    ...AI_PARAM_LIMITS.frequencyPenalty,
    integer: false,
  },
  {
    key: 'presencePenalty',
    group: 'sampling',
    label: 'Presence penalty',
    kind: 'number',
    ...AI_PARAM_LIMITS.presencePenalty,
    integer: false,
  },
  {
    key: 'repetitionPenalty',
    group: 'sampling',
    label: 'Repetition penalty',
    kind: 'number',
    ...AI_PARAM_LIMITS.repetitionPenalty,
    integer: false,
  },
  {
    key: 'seed',
    group: 'sampling',
    label: 'Seed',
    kind: 'number',
    ...AI_PARAM_LIMITS.seed,
    integer: true,
  },
  {
    key: 'reasoningEffort',
    group: 'reasoning',
    label: 'Reasoning effort',
    kind: 'enum',
    options: AI_REASONING_EFFORTS,
    default: AIReasoningEffort.Medium,
  },
  {
    key: 'maxReasoningTokens',
    group: 'reasoning',
    label: 'Max reasoning tokens',
    hint: 'Set this or the reasoning effort, not both.',
    kind: 'number',
    ...AI_PARAM_LIMITS.maxReasoningTokens,
    integer: true,
  },
  {
    key: 'format',
    group: 'structured',
    label: 'Format',
    hint: 'With a JSON schema, the answer is JSON.',
    kind: 'enum',
    options: AI_TEXT_FORMATS,
    default: AITextFormat.Text,
  },
  {
    key: 'maxRepairs',
    group: 'structured',
    label: 'Max repairs',
    hint: 'Extra model calls to fix invalid JSON. Needs a schema or the json format.',
    kind: 'number',
    ...AI_PARAM_LIMITS.maxRepairs,
    integer: true,
  },
  {
    key: 'schema',
    group: 'structured',
    label: 'JSON schema',
    hint: 'The answer comes back as JSON that follows the schema.',
    kind: 'json',
    shape: 'object',
    placeholder:
      '{"type":"object","properties":{"city":{"type":"string"}},"required":["city"]}',
    samples: AI_SCHEMA_SAMPLES,
  },
  {
    key: 'tools',
    group: 'tools',
    label: 'Tools',
    hint: 'Tools the model may ask to call. Appwrite never runs them.',
    kind: 'json',
    shape: 'array',
    placeholder:
      '[{"name":"getWeather","description":"Current weather in a city.","parameters":{"type":"object","properties":{"city":{"type":"string"}},"required":["city"]}}]',
  },
  {
    key: 'toolChoice',
    group: 'tools',
    label: 'Tool choice',
    kind: 'enum',
    options: AI_TEXT_TOOL_CHOICES,
    default: AITextToolChoice.Auto,
  },
  {
    key: 'toolName',
    group: 'tools',
    label: 'Tool name',
    hint: 'The one tool the model must call. Needs tool choice set to required.',
    kind: 'text',
    maxLength: AI_PARAM_LIMITS.toolName.maxLength,
  },
  {
    key: 'parallelToolCalls',
    group: 'tools',
    label: 'Parallel tool calls',
    hint: 'The model may ask to call several tools in one answer.',
    kind: 'boolean',
    default: true,
  },
  {
    key: 'logprobs',
    group: 'logprobs',
    label: 'Log probabilities',
    hint: 'Return the log probability of each token of the answer.',
    kind: 'boolean',
    default: false,
  },
  {
    key: 'topLogprobs',
    group: 'logprobs',
    label: 'Top log probabilities',
    hint: 'Needs log probabilities turned on.',
    kind: 'number',
    ...AI_PARAM_LIMITS.topLogprobs,
    integer: true,
  },
  AI_SAFETY_IDENTIFIER_PARAM,
]

/** What a field holds: its text, or its tags. Empty means "not sent". */
export type AITextParamValue = string | string[]
export type AITextParamValues = Record<AITextParamKey, AITextParamValue>
export type AITextParamErrors = Partial<Record<AITextParamKey, AIParamError>>

/** What a field starts with: its default, or nothing. */
function getInitialValue(field: AITextParamField): AITextParamValue {
  switch (field.kind) {
    case 'tags':
      return []
    case 'enum':
      return field.default
    case 'boolean':
      return String(field.default)
    default:
      return ''
  }
}

export function getInitialTextParamValues(): AITextParamValues {
  return Object.fromEntries(
    AI_TEXT_PARAM_FIELDS.map((field) => [field.key, getInitialValue(field)]),
  ) as AITextParamValues
}

/** The value of a text-like field. Tags have none. */
export function getTextParamText(
  values: AITextParamValues,
  key: AITextParamKey,
): string {
  const value = values[key]
  return typeof value === 'string' ? value : ''
}

type TextParams = Pick<AIMethodParams<'createTextGeneration'>, AITextParamKey>

/**
 * The params the fields hold, with the ones left empty left out, or why some
 * of them can't be sent.
 */
export function buildTextParams(values: AITextParamValues): {
  params: TextParams
  errors: AITextParamErrors
} {
  const params: Record<string, unknown> = {}
  const errors: AITextParamErrors = {}

  for (const field of AI_TEXT_PARAM_FIELDS) {
    const value = values[field.key]
    if (field.kind === 'tags') {
      if (Array.isArray(value) && value.length > 0) params[field.key] = value
      continue
    }

    const text = typeof value === 'string' ? value : ''
    if (field.kind === 'number') {
      const parsed = parseNumberParam(text, field)
      if (parsed.error) errors[field.key] = parsed.error
      else if (parsed.value !== undefined) params[field.key] = parsed.value
    } else if (field.kind === 'json') {
      const parsed =
        field.shape === 'object'
          ? parseJsonObjectParam(text)
          : parseJsonObjectArrayParam(text)
      if (parsed.error) errors[field.key] = parsed.error
      else if (parsed.value !== undefined) params[field.key] = parsed.value
    } else if (field.kind === 'boolean') {
      // Left as it starts, the model does what it does by default.
      if (
        (text === 'true' || text === 'false') &&
        text !== String(field.default)
      ) {
        params[field.key] = text === 'true'
      }
    } else if (field.kind === 'enum') {
      if (text !== '' && text !== field.default) params[field.key] = text
    } else if (text.trim() !== '') {
      params[field.key] = text.trim()
    }
  }

  return { params: params as TextParams, errors }
}

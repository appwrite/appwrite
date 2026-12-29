/**
 * What the Console knows about AI generations besides what the API returns:
 * how to label and format one, what its errors mean, and the limits and
 * suggestions of the params each create method takes. Limits mirror the
 * validators of Cloud's routes in `Modules/AI/Http/Generations`.
 */

import { localizeDigits } from '@/lib/i18n/currency'
import type { LucideIcon } from 'lucide-react'
import { AudioLines, Image, Type, Video } from 'lucide-react'
import {
  AIImageQuality,
  AIReasoningEffort,
  AISpeechFormat,
  AITextFormat,
  AITextToolChoice,
  AITextVerbosity,
  AIVideoAspectRatio,
  AIVideoResolution,
  Query,
  type Ai,
  type AIGenerationStatus,
  type Models,
} from '@appwrite.io/console'
import { formatCompactCount } from '@/lib/usage/format-metric'

export type AIGenerationType = 'text' | 'image' | 'speech' | 'video'

/** The SDK types `type` as a string, which can't tell its generations apart. */
export type AIGeneration =
  | (Models.AiGenerationText & { type: 'text' })
  | (Models.AiGenerationImage & { type: 'image' })
  | (Models.AiGenerationSpeech & { type: 'speech' })
  | (Models.AiGenerationVideo & { type: 'video' })

/**
 * The params object a method of the AI service takes. `Parameters` reads the
 * last overload, which is the positional one.
 */
export type AIMethodParams<Method extends keyof Ai> = Ai[Method] extends {
  (params: infer Params): unknown
  (...args: never[]): unknown
}
  ? Params
  : never

export const AI_GENERATION_TYPES: AIGenerationType[] = [
  'text',
  'image',
  'speech',
  'video',
]

/** English source copy; translated at render. */
export const AI_GENERATION_TYPE_LABELS: Record<AIGenerationType, string> = {
  text: 'Text',
  image: 'Image',
  speech: 'Speech',
  video: 'Video',
}

export const AI_GENERATION_TYPE_ICONS: Record<AIGenerationType, LucideIcon> = {
  text: Type,
  image: Image,
  speech: AudioLines,
  video: Video,
}

/**
 * The types of generation a model is listed for, in the order of
 * `AI_GENERATION_TYPES`. A type the Console doesn't know yet is left out.
 */
export function getModelTypes(
  model: Pick<Models.AiModel, 'types'>,
): AIGenerationType[] {
  const types: readonly string[] = model.types
  return AI_GENERATION_TYPES.filter((type) => types.includes(type))
}

/**
 * The type a generation with the model starts on: text when the model makes
 * text, or else the first type it is listed for.
 */
export function getModelGenerationType(
  model: Pick<Models.AiModel, 'types'>,
): AIGenerationType {
  return getModelTypes(model)[0] ?? 'text'
}

/** The query that lists the models of one type. */
export function modelTypeQuery(type: AIGenerationType): string {
  return Query.contains('types', [type])
}

type GenerationStatusBadge = {
  /** English source copy; translated at render. */
  label: string
  variant: 'completed' | 'processing' | 'failed' | 'info' | 'outline'
}

const GENERATION_STATUS_BADGES: Record<
  AIGenerationStatus,
  GenerationStatusBadge
> = {
  completed: { label: 'Completed', variant: 'completed' },
  processing: { label: 'Processing', variant: 'processing' },
  failed: { label: 'Failed', variant: 'failed' },
  canceled: { label: 'Canceled', variant: 'info' },
}

export function getGenerationStatusBadge(
  status: string,
): GenerationStatusBadge {
  return (
    GENERATION_STATUS_BADGES[status as AIGenerationStatus] ?? {
      label: status,
      variant: 'outline',
    }
  )
}

/** A duration in seconds, as the API returns it: `840ms`, `1.42s`, `2m 5s`. */
export function formatGenerationDuration(
  seconds: number | null | undefined,
): string {
  if (seconds == null || !Number.isFinite(seconds) || seconds <= 0) return '-'
  // Round before picking the unit, so 0.9996 reads `1s`, never `1000ms`.
  const milliseconds = Math.round(seconds * 1000)
  if (milliseconds < 1000) return `${milliseconds}ms`
  const rounded = Number((milliseconds / 1000).toFixed(2))
  if (rounded < 60) return localizeDigits(`${rounded}s`)
  const whole = Math.round(milliseconds / 1000)
  const minutes = Math.floor(whole / 60)
  const rest = whole % 60
  return rest === 0 ? `${minutes}m` : `${minutes}m ${rest}s`
}

export function formatGenerationCount(count: number): string {
  return formatCompactCount(count, { compact: true })
}

/**
 * What a generation used, by what its model bills: tokens, the characters
 * spoken, or the seconds of video made. Null while it is processing, and when
 * the provider reports nothing.
 */
export type GenerationUsage =
  | { kind: 'tokens'; input: number; output: number }
  | { kind: 'characters'; characters: number }
  | { kind: 'seconds'; seconds: number }

export function getGenerationUsage(
  generation: AIGeneration,
): GenerationUsage | null {
  if (generation.type === 'video') {
    return generation.outputDuration != null
      ? { kind: 'seconds', seconds: generation.outputDuration }
      : null
  }
  if (generation.type === 'speech' && generation.inputCharacters != null) {
    return { kind: 'characters', characters: generation.inputCharacters }
  }
  if (generation.inputTokens != null || generation.outputTokens != null) {
    return {
      kind: 'tokens',
      input: generation.inputTokens ?? 0,
      output: generation.outputTokens ?? 0,
    }
  }
  return null
}

/** The file a media generation saved, once it has one. */
export function getGenerationFile(
  generation: AIGeneration,
): { bucketId: string; fileId: string } | null {
  if (generation.type === 'text') return null
  if (!generation.bucketId || !generation.fileId) return null
  return { bucketId: generation.bucketId, fileId: generation.fileId }
}

/**
 * What the errors of a generation mean, by the type the API stores in
 * `error`. English source copy; translated at render. The API keeps the type
 * only, never the message.
 */
export const AI_GENERATION_ERROR_DESCRIPTIONS: Record<string, string> = {
  ai_provider_rate_limited:
    'The provider rate limited the request. Try again later.',
  ai_provider_unavailable:
    'The provider could not be reached or failed to answer. Try again later.',
  ai_provider_request_invalid:
    'The provider refused the request. A parameter may not be supported by this model.',
  ai_provider_key_invalid:
    'The provider rejected the API key. Update the key in the provider settings.',
  ai_provider_disabled:
    'The provider is disabled. Enable it to send requests through it.',
  ai_provider_not_found: 'The provider of this model could not be found.',
  ai_provider_model_not_allowed:
    'The provider does not allow this model. Add it to the allowed models of the provider.',
  ai_model_not_found: 'The model could not be found.',
  ai_data_policy_blocked:
    'The AI data policy of this project does not allow this model.',
  ai_guardrail_blocked:
    'A guardrail blocked the messages, so nothing was sent to the model.',
  ai_generation_canceled:
    'The connection closed while the answer was streamed. The model still finished, and its tokens are counted.',
  ai_generation_too_large:
    'The request of an async generation is larger than 10 MB.',
  ai_generation_not_queued:
    'The generation could not be queued, so it never started.',
  ai_plan_unsupported: 'The AI service is not available on your plan.',
}

// ---------------------------------------------------------------------------
// Params: enums the API whitelists, and the limits of its numbers.
// ---------------------------------------------------------------------------

export const AI_TEXT_FORMATS = Object.values(AITextFormat)
export const AI_TEXT_TOOL_CHOICES = Object.values(AITextToolChoice)
export const AI_TEXT_VERBOSITIES = Object.values(AITextVerbosity)
export const AI_REASONING_EFFORTS = Object.values(AIReasoningEffort)
export const AI_IMAGE_QUALITIES = Object.values(AIImageQuality)
export const AI_SPEECH_FORMATS = Object.values(AISpeechFormat)
export const AI_VIDEO_RESOLUTIONS = Object.values(AIVideoResolution)
export const AI_VIDEO_ASPECT_RATIOS = Object.values(AIVideoAspectRatio)

/** Limits of the API's numbers and strings, by param. */
export const AI_PARAM_LIMITS = {
  model: { maxLength: 512 },
  maxOutputTokens: { min: 1, max: 1_000_000, step: 1 },
  temperature: { min: 0, max: 2, step: 0.1 },
  topP: { min: 0, max: 1, step: 0.05 },
  topK: { min: 1, max: 1000, step: 1 },
  minP: { min: 0, max: 1, step: 0.05 },
  topA: { min: 0, max: 1, step: 0.05 },
  frequencyPenalty: { min: -2, max: 2, step: 0.1 },
  presencePenalty: { min: -2, max: 2, step: 0.1 },
  repetitionPenalty: { min: 0, max: 2, step: 0.1 },
  seed: { min: 0, step: 1 },
  stop: { maxItems: 4, maxLength: 128 },
  maxReasoningTokens: { min: 1, max: 1_000_000, step: 1 },
  topLogprobs: { min: 0, max: 20, step: 1 },
  maxRepairs: { min: 0, max: 2, step: 1 },
  toolName: { maxLength: 64 },
  tools: { maxItems: 128 },
  safetyIdentifier: { maxLength: 128 },
  prompt: { maxLength: 32_000 },
  size: { maxLength: 32 },
  text: { maxLength: 4096 },
  voice: { maxLength: 128 },
  instructions: { maxLength: 4096 },
  speed: { min: 0.25, max: 4, step: 0.05 },
  seconds: { min: 1, max: 60, step: 1 },
} as const

// ---------------------------------------------------------------------------
// Suggestions for the params the API takes as free strings. A suggestion never
// limits what can be typed: the model decides what it takes.
// ---------------------------------------------------------------------------

/** Sizes the API's docs name. The value goes to the model as it is. */
export const AI_IMAGE_SIZE_SUGGESTIONS = [
  '1024x1024',
  '1536x1024',
  '1024x1536',
  'auto',
]

/** Voices the API's docs name. A voice is one the model names. */
export const AI_SPEECH_VOICE_SUGGESTIONS = ['alloy', 'coral', 'nova']

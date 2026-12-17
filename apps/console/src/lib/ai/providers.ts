/**
 * What the Console knows about AI providers besides what the API returns:
 * the types a project can add, the regions a provider can declare, and the
 * checks the server runs before a generation is sent (the AI data policy and a
 * provider's allowed models), mirrored here so the Console can say why a model
 * can't be used before the user tries it.
 */

import { AIProviderType, AIRegion, type Models } from '@appwrite.io/console'

/** Types a project can create a provider of. `appwrite` is built in. */
export type AIProviderCreateType = Exclude<
  AIProviderType,
  AIProviderType.Appwrite
>

/** The provider every project has built in, for the models Appwrite offers. */
export const APPWRITE_PROVIDER_ID = 'appwrite'

/** Provider IDs no project can take. `routers` is held for routers. */
export const RESERVED_PROVIDER_IDS = [APPWRITE_PROVIDER_ID, 'routers'] as const

/** List totals stop counting here (APP_LIMIT_COUNT on the server). */
export const AI_LIST_TOTAL_LIMIT = 5000

/** Most models a provider can be limited to, and the longest name of one. */
export const AI_PROVIDER_MAX_MODELS = 100
export const AI_PROVIDER_MAX_MODEL_LENGTH = 256

export type AIProviderTypeInfo = {
  id: AIProviderType
  /** Name of the company or service. A proper noun: not translated. */
  name: string
  /** English source copy; translated at render. */
  description: string
  /** A model of this provider, as the provider names it. */
  exampleModel: string
}

export const AI_PROVIDER_TYPES: Record<AIProviderType, AIProviderTypeInfo> = {
  appwrite: {
    id: AIProviderType.Appwrite,
    name: 'Appwrite',
    description: 'Models hosted by Appwrite',
    exampleModel: 'gpt-5.2',
  },
  openai: {
    id: AIProviderType.Openai,
    name: 'OpenAI',
    description: 'GPT and image models',
    exampleModel: 'gpt-6.1-terra',
  },
  anthropic: {
    id: AIProviderType.Anthropic,
    name: 'Anthropic',
    description: 'Claude models',
    exampleModel: 'claude-sonnet-5-5',
  },
  gemini: {
    id: AIProviderType.Gemini,
    name: 'Gemini',
    description: 'Google Gemini models',
    exampleModel: 'gemini-3.5-flash',
  },
  openrouter: {
    id: AIProviderType.Openrouter,
    name: 'OpenRouter',
    description: 'Many models, one key',
    exampleModel: 'anthropic/claude-sonnet-5.5',
  },
  custom: {
    id: AIProviderType.Custom,
    name: 'Custom',
    description: 'Any OpenAI-compatible API',
    exampleModel: 'llama3.3-70b-instruct',
  },
}

/** The types a project can create, in the order the wizard offers them. */
export const AI_PROVIDER_CREATE_TYPES: AIProviderCreateType[] = [
  AIProviderType.Openai,
  AIProviderType.Anthropic,
  AIProviderType.Gemini,
  AIProviderType.Openrouter,
  AIProviderType.Custom,
]

export function getAIProviderTypeInfo(
  type: string | null | undefined,
): AIProviderTypeInfo {
  return AI_PROVIDER_TYPES[type as AIProviderType] ?? AI_PROVIDER_TYPES.custom
}

/** Regions a provider or a model can declare, and a data policy can require. */
export const AI_REGIONS: { id: AIRegion; label: string }[] = [
  { id: AIRegion.Eu, label: 'European Union' },
  { id: AIRegion.Us, label: 'United States' },
  { id: AIRegion.Uk, label: 'United Kingdom' },
  { id: AIRegion.Ca, label: 'Canada' },
  { id: AIRegion.Au, label: 'Australia' },
  { id: AIRegion.Jp, label: 'Japan' },
  { id: AIRegion.Sg, label: 'Singapore' },
  { id: AIRegion.In, label: 'India' },
]

export function getAIRegionLabel(region: string | null | undefined): string {
  return AI_REGIONS.find((item) => item.id === region)?.label ?? region ?? ''
}

/** What a model or a provider declares about the data it is sent. */
export type AIDataTerms = {
  retention: boolean
  training: boolean
  region?: AIRegion | null
}

/** The policy of a project without one: any model may be used. */
export const DEFAULT_AI_DATA_POLICY: Omit<Models.PolicyAiData, '$id'> = {
  retention: true,
  regions: [],
  training: true,
}

export type AIDataPolicyViolation = 'retention' | 'region' | 'training'

/**
 * The first rule of the policy the terms break, in the order the server checks
 * them, or null when the policy allows them. A model that declares no region
 * is allowed only while the policy names no regions.
 */
export function getAIDataPolicyViolation(
  policy: Pick<Models.PolicyAiData, 'retention' | 'regions' | 'training'>,
  terms: AIDataTerms,
): AIDataPolicyViolation | null {
  if (!policy.retention && terms.retention) return 'retention'
  if (
    policy.regions.length > 0 &&
    !policy.regions.includes(terms.region as AIRegion)
  ) {
    return 'region'
  }
  if (!policy.training && terms.training) return 'training'
  return null
}

/**
 * Whether a provider's allowed models take in a model: an entry matches
 * exactly, or as a pattern where `*` stands for any characters. An empty list
 * allows every model.
 */
export function isModelAllowed(allowed: string[], model: string): boolean {
  if (allowed.length === 0) return true
  return allowed.some((entry) => {
    if (entry === model) return true
    if (!entry.includes('*')) return false
    const pattern = entry
      .split('*')
      .map((part) => part.replace(/[.*+?^${}()|[\]\\/-]/g, '\\$&'))
      .join('.*')
    return new RegExp(`^${pattern}$`).test(model)
  })
}

/**
 * Splits `<providerId>/<model>` at the first slash. Provider IDs have none, so
 * the rest is the provider's own model name, slashes and all.
 */
export function splitModel(model: string): {
  providerId: string
  modelId: string
} {
  const separator = model.indexOf('/')
  if (separator === -1) return { providerId: model, modelId: '' }
  return {
    providerId: model.slice(0, separator),
    modelId: model.slice(separator + 1),
  }
}

export function joinModel(providerId: string, modelId: string): string {
  return `${providerId}/${modelId}`
}

/** A list total as the server counts it: `5000+` once it stops counting. */
export function formatAIListTotal(total: number): string {
  return total >= AI_LIST_TOTAL_LIMIT
    ? `${AI_LIST_TOTAL_LIMIT.toLocaleString('en-US').replace(/,/g, '')}+`
    : total.toLocaleString()
}

/**
 * What each type of generation can be made through, besides `appwrite`: the
 * provider types whose APIs make it. Any type makes text.
 */
export const GENERATION_PROVIDER_TYPES: Record<
  'text' | 'image' | 'speech' | 'video',
  AIProviderType[]
> = {
  text: [
    AIProviderType.Appwrite,
    AIProviderType.Openai,
    AIProviderType.Anthropic,
    AIProviderType.Gemini,
    AIProviderType.Openrouter,
    AIProviderType.Custom,
  ],
  image: [
    AIProviderType.Appwrite,
    AIProviderType.Openai,
    AIProviderType.Openrouter,
    AIProviderType.Custom,
  ],
  speech: [
    AIProviderType.Appwrite,
    AIProviderType.Openai,
    AIProviderType.Openrouter,
    AIProviderType.Custom,
  ],
  video: [
    AIProviderType.Appwrite,
    AIProviderType.Openrouter,
    AIProviderType.Custom,
  ],
}

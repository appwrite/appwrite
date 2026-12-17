/**
 * AI response models, copied from `AIGeneration`, `AIGenerationText`,
 * `AIGenerationImage`, `AIGenerationSpeech`, `AIGenerationVideo`,
 * `AIProvider`, `AIModel` and `PolicyAIData` in Cloud's
 * `src/Appwrite/Cloud/Response/Model`. Delete with `service.ts` once the
 * generated SDK carries the `ai` service.
 */

export type AIGenerationType = 'text' | 'image' | 'speech' | 'video'

export type AIGenerationStatus =
  | 'completed'
  | 'failed'
  | 'canceled'
  | 'processing'

export type AITextFinishReason =
  | 'stop'
  | 'length'
  | 'toolCalls'
  | 'contentFilter'
  | 'other'

export type AITextRepairStatus = 'notNeeded' | 'repaired' | 'retried' | 'failed'

export type AITextFormat = 'text' | 'json'
export type AITextToolChoice = 'auto' | 'none' | 'required'
export type AITextVerbosity = 'low' | 'medium' | 'high'
export type AIReasoningEffort =
  | 'none'
  | 'low'
  | 'medium'
  | 'high'
  | 'xhigh'
  | 'max'
export type AIImageQuality = 'low' | 'medium' | 'high' | 'auto'
export type AISpeechFormat = 'mp3' | 'opus' | 'aac' | 'flac' | 'wav' | 'pcm'
export type AIVideoResolution = '480p' | '720p' | '1080p'
export type AIVideoAspectRatio = '16:9' | '9:16'

/** Where a model can run, as the AI data policy and providers name it. */
export type AIRegion = 'eu' | 'us' | 'uk' | 'ca' | 'au' | 'jp' | 'sg' | 'in'

/** What every generation has, whatever it made. */
type AIGenerationBase = {
  /** Generation ID. */
  $id: string
  /** Generation creation time in ISO 8601 format. */
  $createdAt: string
  /** Generation update time in ISO 8601 format: when an `async` one finished. */
  $updatedAt: string
  /** Provider ID and the model that answered, as `<providerId>/<model>`. */
  model: string
  /** How it went. `failed` has the reason in `error`. */
  status: AIGenerationStatus
  /** Type of the error the generation failed with. Empty unless it failed. */
  error: string
  /** Whether the generation runs in the background, created with `async`. */
  async: boolean
  /** How long the generation took, in seconds. */
  duration: number
  /** ID of the API key the generation was created with. Empty without one. */
  apiKeyId: string
  /** IDs of the guardrails that found something in the generation. */
  guardrailIds: string[]
}

export type AIToolCall = {
  id: string
  name: string
  arguments: Record<string, unknown> | string
}

export type AIGenerationText = AIGenerationBase & {
  type: 'text'
  /** Text of the answer. Read later, empty unless the generation is `async`. */
  content: string
  /** Reasoning the model returned before it answered. */
  reasoning: string
  /** The answer as a JSON object, with a `schema` or the `json` format. */
  json: Record<string, unknown> | null
  /** Tools the model asked to call. Appwrite never runs them. */
  toolCalls: AIToolCall[]
  logprobs: unknown[]
  /** Why the model stopped. Null while processing, and when it failed. */
  finishReason?: AITextFinishReason | null
  /** Extra calls made to fix JSON that was still invalid. */
  repairs: number
  /** How the JSON of the answer ended. Null without a `schema` or the `json` format. */
  repairStatus?: AITextRepairStatus | null
  /** Whether the answer was streamed to the caller as the model wrote it. */
  streamed: boolean
  /** Seconds from the request to the first token. Null when none arrived. */
  timeToFirstToken?: number | null
  inputTokens?: number | null
  outputTokens?: number | null
  /** Part of `inputTokens`, read from the provider's prompt cache. */
  cacheReadTokens?: number | null
  /** Part of `inputTokens`, written to the provider's prompt cache. */
  cacheWriteTokens?: number | null
  /** Part of `outputTokens`, spent on reasoning. */
  reasoningTokens?: number | null
}

export type AIGenerationImage = AIGenerationBase & {
  type: 'image'
  /** ID of the Storage bucket the image is saved to. */
  bucketId: string
  /** ID of the file, once `status` is `completed`. Empty before. */
  fileId: string
  /** Size the image was asked for. Null when left to the model. */
  size?: string | null
  quality?: AIImageQuality | null
  inputTokens?: number | null
  outputTokens?: number | null
}

export type AIGenerationSpeech = AIGenerationBase & {
  type: 'speech'
  bucketId: string
  fileId: string
  /** Voice the speech was asked for, as the model names it. */
  voice: string
  format: AISpeechFormat
  /** Speed the speech was asked for. Null when left to the model. */
  speed?: number | null
  inputTokens?: number | null
  outputTokens?: number | null
  /** Characters of the text spoken, for a model billed by characters. */
  inputCharacters?: number | null
  /** Seconds of the audio made. Null until it completed. */
  outputDuration?: number | null
}

export type AIGenerationVideo = AIGenerationBase & {
  type: 'video'
  bucketId: string
  fileId: string
  /** Length the video was asked for, in seconds. Null when left to the model. */
  seconds?: number | null
  resolution?: AIVideoResolution | null
  aspectRatio?: AIVideoAspectRatio | null
  /** Seconds of the video made. Null until it completed. */
  outputDuration?: number | null
}

export type AIGeneration =
  | AIGenerationText
  | AIGenerationImage
  | AIGenerationSpeech
  | AIGenerationVideo

export type AIGenerationList = {
  total: number
  generations: AIGeneration[]
}

/** One message of a text generation. */
export type AIMessage = {
  role: 'system' | 'user' | 'assistant' | 'tool'
  content: string | AIMessagePart[]
}

export type AIMessagePart =
  | { type: 'text'; text: string }
  | { type: 'image' | 'audio' | 'video'; url: string }
  | { type: 'file'; url: string; name?: string }

/** Params of `createTextGeneration`, as its route declares them. */
export type AITextGenerationParams = {
  model: string
  messages: AIMessage[]
  format?: AITextFormat
  schema?: Record<string, unknown>
  tools?: Record<string, unknown>[]
  toolChoice?: AITextToolChoice
  toolName?: string
  maxOutputTokens?: number
  temperature?: number
  topP?: number
  topK?: number
  minP?: number
  topA?: number
  frequencyPenalty?: number
  presencePenalty?: number
  repetitionPenalty?: number
  seed?: number
  stop?: string[]
  verbosity?: AITextVerbosity
  reasoningEffort?: AIReasoningEffort
  maxReasoningTokens?: number
  parallelToolCalls?: boolean
  logprobs?: boolean
  topLogprobs?: number
  maxRepairs?: number
  safetyIdentifier?: string
  async?: boolean
}

/** `createTextGenerationStream` takes the same params, but `async` and `maxRepairs`. */
export type AITextGenerationStreamParams = Omit<
  AITextGenerationParams,
  'async' | 'maxRepairs'
>

/** What the routes that save a file share. */
type AIMediaGenerationParams = {
  model: string
  bucketId: string
  fileId?: string
  permissions?: string[]
  safetyIdentifier?: string
}

export type AIImageGenerationParams = AIMediaGenerationParams & {
  prompt: string
  size?: string
  quality?: AIImageQuality
  async?: boolean
}

export type AISpeechGenerationParams = AIMediaGenerationParams & {
  text: string
  voice: string
  format?: AISpeechFormat
  instructions?: string
  speed?: number
  async?: boolean
}

/** A video always runs in the background, so there is no `async`. */
export type AIVideoGenerationParams = AIMediaGenerationParams & {
  prompt: string
  seconds?: number
  resolution?: AIVideoResolution
  aspectRatio?: AIVideoAspectRatio
}

/** The error a stream ends with once it has started. */
export type AIStreamError = {
  message: string
  code: number
  type: string
}

/** What `createTextGenerationStream` reports while the model writes. */
export type AITextGenerationStreamHandlers = {
  /** A piece of the answer's text. */
  onDelta?: (content: string) => void
  /** A piece of reasoning, when the model shows it. */
  onReasoning?: (content: string) => void
}

/** The project's AI data policy: which models its generations may use. */
export type AIDataPolicy = {
  $id?: string
  /** Whether models that may keep the data may be used. */
  retention: boolean
  /** Regions models must run in. Empty when any region is allowed. */
  regions: AIRegion[]
  /** Whether models that may train on the data may be used. */
  training: boolean
}

/** Types a project can create a provider of. */
export type AIProviderCreateType =
  | 'openai'
  | 'anthropic'
  | 'gemini'
  | 'openrouter'
  | 'custom'

/** `appwrite` is the provider every project has built in. It is read-only. */
export type AIProviderType = AIProviderCreateType | 'appwrite'

export type AIProvider = {
  /** Provider ID. Generations name it in front of the model. */
  $id: string
  /** Provider creation date in ISO 8601 format. */
  $createdAt: string
  /** Provider update date in ISO 8601 format. */
  $updatedAt: string
  /** Provider name. */
  name: string
  /** Company or service the API key belongs to. */
  provider: AIProviderType
  /** Whether requests can be sent through this provider. */
  enabled: boolean
  /** Models this provider may be used with. Empty when every model is allowed. */
  models: string[]
  /** Custom providers only: the base URL Appwrite detected. Empty for others. */
  endpoint: string
  /** Whether the provider may keep the data it is sent, as the project declared it. */
  retention: boolean
  /** Whether the provider may train on the data it is sent, as the project declared it. */
  training: boolean
  /** Region the provider runs in, as the project declared it. Null when not declared. */
  region?: AIRegion | null
  /** The first and last characters of the stored API key. Empty for `appwrite`. */
  hint: string
}

export type AIProviderList = {
  total: number
  providers: AIProvider[]
}

export type AIModel = {
  /** Model ID, as the provider names it. It may have slashes of its own. */
  $id: string
  /** ID of the provider the model is used through. */
  providerId: string
  /** Most tokens the model takes in one request. Null when the provider doesn't say. */
  contextTokens?: number | null
  /** Most tokens the model writes in one answer. Null when the provider doesn't say. */
  maxOutputTokens?: number | null
  /** Params of `createTextGeneration` the model is known to accept. */
  supportedParameters: string[]
  /** Whether the model may keep the data it is sent. */
  retention: boolean
  /** Whether the model may train on the data it is sent. */
  training: boolean
  /** Region the model runs in. Null when the model doesn't say. */
  region?: AIRegion | null
}

export type AIModelList = {
  total: number
  models: AIModel[]
}

/** Params every create provider route takes. `endpoint` is the custom type's only. */
export type AIProviderCreateParams = {
  providerId: string
  name: string
  apiKey: string
  enabled?: boolean
  models?: string[]
  retention?: boolean
  training?: boolean
  region?: AIRegion | null
}

/** Only the params sent change. `region: null` clears it. */
export type AIProviderUpdateParams = {
  providerId: string
  name?: string
  apiKey?: string
  enabled?: boolean
  models?: string[]
  retention?: boolean
  training?: boolean
  region?: AIRegion | null
}

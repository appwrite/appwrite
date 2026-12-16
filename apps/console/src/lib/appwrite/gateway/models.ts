/**
 * Gateway response models, copied from `GatewayProvider` and `GatewayModel` in
 * Cloud's `src/Appwrite/Cloud/Response/Model`. Delete with `service.ts` once
 * the generated SDK carries the `gateway` service.
 */

import type { AIRegion } from '@/lib/appwrite/ai'

/** Types a project can create a provider of. */
export type GatewayProviderCreateType =
  | 'openai'
  | 'anthropic'
  | 'gemini'
  | 'openrouter'
  | 'custom'

/** `appwrite` is the provider every project has built in. It is read-only. */
export type GatewayProviderType = GatewayProviderCreateType | 'appwrite'

export type GatewayProvider = {
  /** Provider ID. Generations name it in front of the model. */
  $id: string
  /** Provider creation date in ISO 8601 format. */
  $createdAt: string
  /** Provider update date in ISO 8601 format. */
  $updatedAt: string
  /** Provider name. */
  name: string
  /** Company or service the API key belongs to. */
  provider: GatewayProviderType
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

export type GatewayProviderList = {
  total: number
  providers: GatewayProvider[]
}

export type GatewayModel = {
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

export type GatewayModelList = {
  total: number
  models: GatewayModel[]
}

/** Params every create provider route takes. `endpoint` is the custom type's only. */
export type GatewayProviderCreateParams = {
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
export type GatewayProviderUpdateParams = {
  providerId: string
  name?: string
  apiKey?: string
  enabled?: boolean
  models?: string[]
  retention?: boolean
  training?: boolean
  region?: AIRegion | null
}

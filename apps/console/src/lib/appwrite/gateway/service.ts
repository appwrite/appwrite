/**
 * Hand-written Gateway client: the Gateway service is Cloud only and has not
 * shipped in a Console SDK release yet, so the generated SDK carries no
 * `Gateway` service. Keep it in step with Cloud's
 * `src/Appwrite/Cloud/Platform/Modules/Gateway`, and delete this folder for
 * the generated one once it ships.
 */

import type { Client } from '@appwrite.io/console'

import type {
  GatewayModel,
  GatewayModelList,
  GatewayProvider,
  GatewayProviderCreateParams,
  GatewayProviderCreateType,
  GatewayProviderList,
  GatewayProviderUpdateParams,
} from './models'

export class Gateway {
  client: Client

  constructor(client: Client) {
    this.client = client
  }

  /** List the providers of the project, `appwrite` first. Keys are never returned. */
  listProviders(
    params: { queries?: string[]; total?: boolean } = {},
  ): Promise<GatewayProviderList> {
    return this.client.call(
      'GET',
      this.uri('/gateway/providers'),
      this.headers(),
      defined(params),
    )
  }

  getProvider(params: { providerId: string }): Promise<GatewayProvider> {
    return this.client.call(
      'GET',
      this.uri(this.provider(params.providerId)),
      this.headers(),
      {},
    )
  }

  /** `appwrite` can't be deleted. */
  deleteProvider(params: { providerId: string }): Promise<unknown> {
    return this.client.call(
      'DELETE',
      this.uri(this.provider(params.providerId)),
      this.json(),
      {},
    )
  }

  createOpenAIProvider(
    params: GatewayProviderCreateParams,
  ): Promise<GatewayProvider> {
    return this.create('openai', params)
  }

  updateOpenAIProvider(
    params: GatewayProviderUpdateParams,
  ): Promise<GatewayProvider> {
    return this.update('openai', params)
  }

  createAnthropicProvider(
    params: GatewayProviderCreateParams,
  ): Promise<GatewayProvider> {
    return this.create('anthropic', params)
  }

  updateAnthropicProvider(
    params: GatewayProviderUpdateParams,
  ): Promise<GatewayProvider> {
    return this.update('anthropic', params)
  }

  createGeminiProvider(
    params: GatewayProviderCreateParams,
  ): Promise<GatewayProvider> {
    return this.create('gemini', params)
  }

  updateGeminiProvider(
    params: GatewayProviderUpdateParams,
  ): Promise<GatewayProvider> {
    return this.update('gemini', params)
  }

  createOpenRouterProvider(
    params: GatewayProviderCreateParams,
  ): Promise<GatewayProvider> {
    return this.create('openrouter', params)
  }

  updateOpenRouterProvider(
    params: GatewayProviderUpdateParams,
  ): Promise<GatewayProvider> {
    return this.update('openrouter', params)
  }

  /** Appwrite checks the key and detects the base URL of the API before saving. */
  createCustomProvider(
    params: GatewayProviderCreateParams & { endpoint: string },
  ): Promise<GatewayProvider> {
    return this.create('custom', params)
  }

  updateCustomProvider(
    params: GatewayProviderUpdateParams & { endpoint?: string },
  ): Promise<GatewayProvider> {
    return this.update('custom', params)
  }

  /**
   * List the models a provider offers to `createTextGeneration`. A project's
   * own provider lists what it offers to its key right now, narrowed to the
   * models it allows. The total stops counting at 5000.
   */
  listModels(params: {
    providerId: string
    queries?: string[]
    total?: boolean
  }): Promise<GatewayModelList> {
    const { providerId, ...payload } = params
    return this.client.call(
      'GET',
      this.uri(`${this.provider(providerId)}/models`),
      this.headers(),
      defined(payload),
    )
  }

  getModel(params: {
    providerId: string
    modelId: string
  }): Promise<GatewayModel> {
    return this.client.call(
      'GET',
      // A slash in a model ID, as in OpenRouter's, is encoded in the path.
      this.uri(
        `${this.provider(params.providerId)}/models/${encodeURIComponent(params.modelId)}`,
      ),
      this.headers(),
      {},
    )
  }

  private create(
    type: GatewayProviderCreateType,
    params: GatewayProviderCreateParams & { endpoint?: string },
  ): Promise<GatewayProvider> {
    return this.client.call(
      'POST',
      this.uri(`/gateway/providers/${type}`),
      this.json(),
      defined(params),
    )
  }

  private update(
    type: GatewayProviderCreateType,
    params: GatewayProviderUpdateParams & { endpoint?: string },
  ): Promise<GatewayProvider> {
    const { providerId, ...payload } = params
    return this.client.call(
      'PATCH',
      this.uri(`/gateway/providers/${type}/${encodeURIComponent(providerId)}`),
      this.json(),
      defined(payload),
    )
  }

  private provider(providerId: string): string {
    return `/gateway/providers/${encodeURIComponent(providerId)}`
  }

  private uri(apiPath: string): URL {
    return new URL(this.client.config.endpoint + apiPath)
  }

  private headers(): Record<string, string> {
    return {
      'X-Appwrite-Project': this.client.config.project,
      accept: 'application/json',
    }
  }

  private json(): Record<string, string> {
    return { ...this.headers(), 'content-type': 'application/json' }
  }
}

/** A param left `undefined` is left out. `null` is sent: it clears `region`. */
function defined<T extends object>(params: T): Record<string, unknown> {
  return Object.fromEntries(
    Object.entries(params).filter(([, value]) => typeof value !== 'undefined'),
  )
}

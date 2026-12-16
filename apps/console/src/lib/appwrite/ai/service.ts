/**
 * Hand-written AI client: the AI service is Cloud only and has not shipped in a
 * Console SDK release yet, so the generated SDK carries no `AI` service and its
 * `project` service has no `updateAIDataPolicy`. Keep it in step with Cloud's
 * `src/Appwrite/Cloud/Platform/Modules/AI` and
 * `Modules/Project/Http/Project/Policies/AIData`, and delete this folder for
 * the generated one once it ships.
 */

import { AppwriteException, type Client } from '@appwrite.io/console'

import type {
  AIDataPolicy,
  AIGeneration,
  AIGenerationImage,
  AIGenerationList,
  AIGenerationSpeech,
  AIGenerationText,
  AIGenerationVideo,
  AIImageGenerationParams,
  AIRegion,
  AISpeechGenerationParams,
  AIStreamError,
  AITextGenerationParams,
  AITextGenerationStreamHandlers,
  AITextGenerationStreamParams,
  AIVideoGenerationParams,
} from './models'
import { readServerSentEvents } from './server-sent-events'

/** ID of the AI data policy among the project's policies. */
export const AI_DATA_POLICY_ID = 'ai-data'

export class AI {
  client: Client

  constructor(client: Client) {
    this.client = client
  }

  /** List the project's generations of every type, newest first. */
  listGenerations(
    params: { queries?: string[]; total?: boolean } = {},
  ): Promise<AIGenerationList> {
    const payload: Record<string, unknown> = {}
    if (typeof params.queries !== 'undefined') {
      payload['queries'] = params.queries
    }
    if (typeof params.total !== 'undefined') {
      payload['total'] = params.total
    }
    return this.client.call(
      'GET',
      this.uri('/ai/generations'),
      this.headers(),
      payload,
    )
  }

  /** Only an `async` text generation keeps its answer. */
  getGeneration(params: { generationId: string }): Promise<AIGeneration> {
    return this.client.call(
      'GET',
      this.uri(this.generation(params.generationId)),
      this.headers(),
      {},
    )
  }

  /** The file an image, speech or video generation saved stays in its bucket. */
  deleteGeneration(params: { generationId: string }): Promise<unknown> {
    return this.client.call(
      'DELETE',
      this.uri(this.generation(params.generationId)),
      this.json(),
      {},
    )
  }

  /**
   * Send messages to a model and get its answer. With `async`, the generation
   * comes back `processing` and finishes in the background.
   */
  createTextGeneration(
    params: AITextGenerationParams,
  ): Promise<AIGenerationText> {
    return this.client.call(
      'POST',
      this.uri('/ai/generations/text'),
      this.json(),
      defined(params),
    )
  }

  /**
   * Send messages to a model and read its answer as the model writes it, as
   * server-sent events. No SDK reads them yet, so this one calls the REST API.
   * Resolves with the generation of the last event. A request refused before
   * the model writes anything, or an `error` event, rejects with an
   * `AppwriteException`. Aborting the signal closes the connection: the model
   * still finishes, and the generation is logged as `canceled`.
   */
  async createTextGenerationStream(
    params: AITextGenerationStreamParams,
    handlers: AITextGenerationStreamHandlers = {},
    signal?: AbortSignal,
  ): Promise<AIGenerationText> {
    const response = await fetch(this.uri('/ai/generations/text/stream'), {
      method: 'POST',
      credentials: 'include',
      headers: {
        ...this.client.headers,
        ...this.json(),
        accept: 'text/event-stream',
        ...fallbackCookies(),
      },
      body: JSON.stringify(defined(params)),
      signal,
    })

    if (!response.ok || !response.body) {
      const body = await response.json().catch(() => null)
      throw new AppwriteException(
        body?.message ?? 'The generation could not be started.',
        body?.code ?? response.status,
        body?.type ?? '',
        JSON.stringify(body ?? {}),
      )
    }

    let generation: AIGenerationText | null = null
    for await (const event of readServerSentEvents(response.body)) {
      if (event.event === 'delta') {
        handlers.onDelta?.(String(event.data.content ?? ''))
      } else if (event.event === 'reasoning') {
        handlers.onReasoning?.(String(event.data.content ?? ''))
      } else if (event.event === 'generation') {
        generation = event.data as AIGenerationText
      } else if (event.event === 'error') {
        const error = event.data as AIStreamError
        throw new AppwriteException(
          error.message,
          error.code,
          error.type,
          JSON.stringify(error),
        )
      }
    }

    if (!generation) {
      throw new AppwriteException(
        'The stream ended before the generation arrived.',
        0,
        '',
        '',
      )
    }
    return generation
  }

  /** Generate an image from a prompt and save it to a Storage bucket. */
  createImageGeneration(
    params: AIImageGenerationParams,
  ): Promise<AIGenerationImage> {
    return this.client.call(
      'POST',
      this.uri('/ai/generations/image'),
      this.json(),
      defined(params),
    )
  }

  /** Turn text into speech and save the audio to a Storage bucket. */
  createSpeechGeneration(
    params: AISpeechGenerationParams,
  ): Promise<AIGenerationSpeech> {
    return this.client.call(
      'POST',
      this.uri('/ai/generations/speech'),
      this.json(),
      defined(params),
    )
  }

  /** Generate a video from a prompt. It always runs in the background. */
  createVideoGeneration(
    params: AIVideoGenerationParams,
  ): Promise<AIGenerationVideo> {
    return this.client.call(
      'POST',
      this.uri('/ai/generations/video'),
      this.json(),
      defined(params),
    )
  }

  /** The project's AI data policy. Without one, any model may be used. */
  getDataPolicy(): Promise<AIDataPolicy> {
    return this.client.call(
      'GET',
      this.uri(`/project/policies/${AI_DATA_POLICY_ID}`),
      this.headers(),
      {},
    )
  }

  /** Only the params sent change. Empty `regions` allows any region. */
  updateDataPolicy(params: {
    retention?: boolean
    regions?: AIRegion[]
    training?: boolean
  }): Promise<AIDataPolicy> {
    return this.client.call(
      'PATCH',
      this.uri(`/project/policies/${AI_DATA_POLICY_ID}`),
      this.json(),
      defined(params),
    )
  }

  private generation(generationId: string): string {
    return `/ai/generations/${encodeURIComponent(generationId)}`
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

/** A param left `undefined` is left out, so the API uses its default. */
function defined<T extends object>(params: T): Record<string, unknown> {
  return Object.fromEntries(
    Object.entries(params).filter(([, value]) => typeof value !== 'undefined'),
  )
}

/** The session the SDK sends as a header when cookies are restricted. */
function fallbackCookies(): Record<string, string> {
  if (typeof window === 'undefined') return {}
  try {
    const cookieFallback = window.localStorage.getItem('cookieFallback')
    return cookieFallback ? { 'X-Fallback-Cookies': cookieFallback } : {}
  } catch {
    return {}
  }
}

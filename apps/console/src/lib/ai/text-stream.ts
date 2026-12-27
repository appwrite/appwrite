import type { Models, StreamEvent } from '@appwrite.io/console'

/**
 * Reads the events of `ai.createTextGenerationStream`: hands on each piece of
 * the answer, and resolves with the generation of the last event. A refused
 * request and an `error` event reject, as the SDK throws them. The SDK takes no
 * `AbortSignal`: returning its generator closes the connection, also while it
 * waits for an event. The model still finishes, and the generation is logged as
 * `canceled`.
 */
export async function readTextGenerationStream(
  stream: AsyncGenerator<StreamEvent, void, undefined>,
  handlers: {
    onDelta: (content: string) => void
    /** A piece of reasoning, when the model shows it. */
    onReasoning: () => void
  },
  signal: AbortSignal,
): Promise<Models.AiGenerationText> {
  const stop = () => void stream.return()
  signal.addEventListener('abort', stop, { once: true })

  let generation: Models.AiGenerationText | null = null
  try {
    for await (const { name, data } of stream) {
      if (name === 'delta') handlers.onDelta(String(data.content ?? ''))
      else if (name === 'reasoning') handlers.onReasoning()
      else if (name === 'generation') generation = data
    }
  } finally {
    signal.removeEventListener('abort', stop)
  }

  if (!generation) {
    throw new Error('The stream ended before the generation arrived.')
  }
  return generation
}

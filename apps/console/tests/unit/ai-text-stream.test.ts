import { afterEach, describe, expect, test } from 'bun:test'
import { Ai, AppwriteException, Client } from '@appwrite.io/console'
import { readTextGenerationStream } from '@/lib/ai/text-stream'

const originalFetch = globalThis.fetch
afterEach(() => {
  globalThis.fetch = originalFetch
})

const event = (name: string, data: unknown) =>
  `event: ${name}\ndata: ${JSON.stringify(data)}\n\n`

const unavailable = {
  message: 'The provider stopped answering.',
  code: 502,
  type: 'ai_provider_unavailable',
}

/**
 * Runs the SDK's own stream against a response, so a change in how the SDK
 * reads, throws or stops fails here. A stream left `open` stays connected.
 */
function run(body: string, { status = 200, open = false } = {}) {
  const seen: string[] = []
  const controller = new AbortController()
  let request: RequestInit | undefined

  globalThis.fetch = (async (_url: unknown, init?: RequestInit) => {
    request = init
    const stream = new ReadableStream<Uint8Array>({
      start(stream) {
        stream.enqueue(new TextEncoder().encode(body))
        if (!open) stream.close()
        init?.signal?.addEventListener('abort', () => {
          try {
            stream.error(init.signal?.reason)
          } catch {
            // Closed already.
          }
        })
      },
    })
    return new Response(stream, { status })
  }) as typeof fetch

  const client = new Client()
    .setEndpoint('https://cloud.example.com/v1')
    .setProject('deskpass')
    .setMode('admin')
  const result = readTextGenerationStream(
    new Ai(client).createTextGenerationStream({
      model: 'appwrite/gpt-5.2',
      messages: [{ role: 'user', content: 'Say hello.' }],
    }),
    {
      onDelta: (content) => seen.push(content),
      onReasoning: () => seen.push('(reasoning)'),
    },
    controller.signal,
  )
  return { result, seen, controller, request: () => request }
}

describe('readTextGenerationStream', () => {
  test('hands on the pieces and resolves with the generation', async () => {
    const { result, seen, request } = run(
      event('reasoning', { content: 'Short.' }) +
        event('delta', { content: 'Hel' }) +
        ': ping\n\n' +
        event('delta', { content: 'lo' }) +
        event('generation', { $id: 'generation-1', content: 'Hello' }),
    )
    expect(await result).toMatchObject({ $id: 'generation-1' })
    expect(seen).toEqual(['(reasoning)', 'Hel', 'lo'])
    expect(request()?.headers).toMatchObject({
      'X-Appwrite-Project': 'deskpass',
      'X-Appwrite-Mode': 'admin',
      accept: 'text/event-stream',
    })
    expect(request()?.credentials).toBe('include')
  })

  test('rejects with the error of an error event', async () => {
    const { result, seen } = run(
      event('delta', { content: 'Hel' }) + event('error', unavailable),
    )
    const error = await result.catch((reason: unknown) => reason)
    expect(error).toBeInstanceOf(AppwriteException)
    expect(error).toMatchObject(unavailable)
    expect(seen).toEqual(['Hel'])
  })

  test('rejects with the error of a refused request', async () => {
    const { result } = run(JSON.stringify(unavailable), { status: 502 })
    const error = await result.catch((reason: unknown) => reason)
    expect(error).toBeInstanceOf(AppwriteException)
    expect(error).toMatchObject(unavailable)
  })

  test('rejects when the stream ends without a generation', async () => {
    const { result } = run(event('delta', { content: 'Hel' }))
    await expect(result).rejects.toThrow('The stream ended')
  })

  test('stops while the stream waits for its first event', async () => {
    const { result, controller, request } = run('', { open: true })
    setTimeout(() => controller.abort(), 10)
    expect(await result.catch((error: Error) => error.message)).toContain(
      'The stream ended',
    )
    expect(request()?.signal?.aborted).toBe(true)
  })
})

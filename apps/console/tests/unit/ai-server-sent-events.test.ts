import { describe, expect, test } from 'bun:test'
import {
  parseServerSentEvent,
  readServerSentEvents,
  type ServerSentEvent,
} from '@/lib/appwrite/ai/server-sent-events'

/** A stream that delivers the chunks one by one, as a network would. */
function streamOf(chunks: (string | Uint8Array)[]): ReadableStream<Uint8Array> {
  const encoder = new TextEncoder()
  return new ReadableStream<Uint8Array>({
    start(controller) {
      for (const chunk of chunks) {
        controller.enqueue(
          typeof chunk === 'string' ? encoder.encode(chunk) : chunk,
        )
      }
      controller.close()
    },
  })
}

async function collect(
  chunks: (string | Uint8Array)[],
): Promise<ServerSentEvent[]> {
  const events: ServerSentEvent[] = []
  for await (const event of readServerSentEvents(streamOf(chunks))) {
    events.push(event)
  }
  return events
}

describe('parseServerSentEvent', () => {
  test('reads the event name and its JSON data', () => {
    expect(
      parseServerSentEvent('event: delta\ndata: {"content":"Hello"}'),
    ).toEqual({ event: 'delta', data: { content: 'Hello' } })
  })

  test('names an event without a name "message"', () => {
    expect(parseServerSentEvent('data: {"content":"Hello"}')).toEqual({
      event: 'message',
      data: { content: 'Hello' },
    })
  })

  test('takes a field with no space after the colon', () => {
    expect(parseServerSentEvent('event:delta\ndata:{"content":"a"}')).toEqual({
      event: 'delta',
      data: { content: 'a' },
    })
  })

  test('removes only the one space that belongs to the field', () => {
    expect(parseServerSentEvent('event:  delta\ndata: {"a":1}')?.event).toBe(
      ' delta',
    )
  })

  test('joins the data lines of one event', () => {
    expect(
      parseServerSentEvent(
        'event: generation\ndata: {"status":\ndata: "completed"}',
      ),
    ).toEqual({ event: 'generation', data: { status: 'completed' } })
  })

  test('keeps colons that belong to the data', () => {
    expect(
      parseServerSentEvent('event: delta\ndata: {"content":"a: b"}'),
    ).toEqual({ event: 'delta', data: { content: 'a: b' } })
  })

  test('skips comments and unknown fields', () => {
    expect(parseServerSentEvent(': ping')).toBeNull()
    expect(
      parseServerSentEvent(': ping\nid: 7\nretry: 100\nevent: delta\ndata: {}'),
    ).toEqual({ event: 'delta', data: {} })
  })

  test('is null for an event without data', () => {
    expect(parseServerSentEvent('')).toBeNull()
    expect(parseServerSentEvent('event: delta')).toBeNull()
  })

  test('is null when the data is not a JSON object', () => {
    expect(parseServerSentEvent('event: delta\ndata: {"content":')).toBeNull()
    expect(parseServerSentEvent('event: delta\ndata: [DONE]')).toBeNull()
    expect(parseServerSentEvent('event: delta\ndata: [1,2]')).toBeNull()
    expect(parseServerSentEvent('event: delta\ndata: "text"')).toBeNull()
    expect(parseServerSentEvent('event: delta\ndata: null')).toBeNull()
  })
})

describe('readServerSentEvents', () => {
  test('yields each event of a stream in order', async () => {
    expect(
      await collect([
        'event: delta\ndata: {"content":"Hel"}\n\n',
        'event: delta\ndata: {"content":"lo"}\n\n',
        'event: generation\ndata: {"$id":"gen-1","status":"completed"}\n\n',
      ]),
    ).toEqual([
      { event: 'delta', data: { content: 'Hel' } },
      { event: 'delta', data: { content: 'lo' } },
      { event: 'generation', data: { $id: 'gen-1', status: 'completed' } },
    ])
  })

  test('puts together events that arrive split across chunks', async () => {
    expect(
      await collect([
        'event: del',
        'ta\ndata: {"cont',
        'ent":"Hello"}\n',
        '\nevent: reasoning\ndata: {"content":"Thinking"}\n\nevent: delta\n',
        'data: {"content":"!"}\n\n',
      ]),
    ).toEqual([
      { event: 'delta', data: { content: 'Hello' } },
      { event: 'reasoning', data: { content: 'Thinking' } },
      { event: 'delta', data: { content: '!' } },
    ])
  })

  test('reads several events from one chunk', async () => {
    expect(
      await collect([
        'event: delta\ndata: {"content":"a"}\n\nevent: delta\ndata: {"content":"b"}\n\n',
      ]),
    ).toEqual([
      { event: 'delta', data: { content: 'a' } },
      { event: 'delta', data: { content: 'b' } },
    ])
  })

  test('puts together a character whose bytes are split across chunks', async () => {
    const bytes = new TextEncoder().encode(
      'event: delta\ndata: {"content":"café"}\n\n',
    )
    // "é" is two bytes: cut between them.
    const cut = bytes.indexOf(0xc3) + 1
    expect(await collect([bytes.slice(0, cut), bytes.slice(cut)])).toEqual([
      { event: 'delta', data: { content: 'café' } },
    ])
  })

  test('skips the ": ping" comments that keep a quiet connection open', async () => {
    expect(
      await collect([
        ': ping\n\n',
        'event: delta\ndata: {"content":"a"}\n\n',
        ': ping\n\n: ping\n\n',
        'event: delta\ndata: {"content":"b"}\n\n',
      ]),
    ).toEqual([
      { event: 'delta', data: { content: 'a' } },
      { event: 'delta', data: { content: 'b' } },
    ])
  })

  test('reads lines that end with \\r\\n', async () => {
    expect(
      await collect([
        'event: delta\r\ndata: {"content":"a"}\r\n\r\n: ping\r\n\r\n',
        'event: generation\r\ndata: {"status":"completed"}\r\n\r\n',
      ]),
    ).toEqual([
      { event: 'delta', data: { content: 'a' } },
      { event: 'generation', data: { status: 'completed' } },
    ])
  })

  test('yields a last event that has no blank line after it', async () => {
    expect(
      await collect([
        'event: delta\ndata: {"content":"a"}\n\n',
        'event: error\ndata: {"message":"Rate limited","code":429,"type":"ai_provider_rate_limited"}',
      ]),
    ).toEqual([
      { event: 'delta', data: { content: 'a' } },
      {
        event: 'error',
        data: {
          message: 'Rate limited',
          code: 429,
          type: 'ai_provider_rate_limited',
        },
      },
    ])
  })

  test('ignores an event whose data is not valid JSON and reads on', async () => {
    expect(
      await collect([
        'event: delta\ndata: {"content":\n\n',
        'event: delta\ndata: {"content":"a"}\n\n',
        'data: [DONE]\n\n',
      ]),
    ).toEqual([{ event: 'delta', data: { content: 'a' } }])
  })

  test('yields nothing for an empty stream', async () => {
    expect(await collect([])).toEqual([])
    expect(await collect(['', '\n\n'])).toEqual([])
  })

  test('lets go of the stream when the reader stops early', async () => {
    const stream = streamOf([
      'event: delta\ndata: {"content":"a"}\n\n',
      'event: delta\ndata: {"content":"b"}\n\n',
    ])
    for await (const event of readServerSentEvents(stream)) {
      expect(event.data.content).toBe('a')
      break
    }
    expect(stream.locked).toBe(false)
  })

  // A chunk can end between the two characters of a line end.
  test('reads a \\r\\n that is split across chunks as one line end', async () => {
    expect(
      await collect(['event: delta\r', '\ndata: {"content":"a"}\r\n\r\n']),
    ).toEqual([{ event: 'delta', data: { content: 'a' } }])
  })
})

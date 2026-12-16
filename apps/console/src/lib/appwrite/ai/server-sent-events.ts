/**
 * Reads server-sent events as `ai.createTextGenerationStream` sends them: an
 * `event:` line with the name of the event, a `data:` line with its JSON, and a
 * blank line that ends it. A line that starts with `:` is a comment, such as
 * the `: ping` that keeps a quiet connection open, and is skipped.
 */

export type ServerSentEvent = {
  /** Name of the event. `message` when the event has none. */
  event: string
  data: Record<string, unknown>
}

/** Parses one event, the lines between two blank lines. Null for a comment or an event without JSON data. */
export function parseServerSentEvent(block: string): ServerSentEvent | null {
  let event = 'message'
  const data: string[] = []

  for (const line of block.split('\n')) {
    if (line === '' || line.startsWith(':')) continue
    const separator = line.indexOf(':')
    const field = separator === -1 ? line : line.slice(0, separator)
    // One space after the colon belongs to the field, not to its value.
    const value =
      separator === -1 ? '' : line.slice(separator + 1).replace(/^ /, '')
    if (field === 'event') event = value
    else if (field === 'data') data.push(value)
  }

  if (data.length === 0) return null

  try {
    const parsed: unknown = JSON.parse(data.join('\n'))
    if (parsed === null || typeof parsed !== 'object' || Array.isArray(parsed))
      return null
    return { event, data: parsed as Record<string, unknown> }
  } catch {
    return null
  }
}

/** Yields each event of a stream as it arrives, however the bytes are split. */
export async function* readServerSentEvents(
  stream: ReadableStream<Uint8Array>,
): AsyncGenerator<ServerSentEvent> {
  const reader = stream.getReader()
  const decoder = new TextDecoder()
  let buffer = ''

  try {
    while (true) {
      const { done, value } = await reader.read()
      buffer += decoder.decode(value ?? new Uint8Array(), { stream: !done })
      // Events end with a blank line. Line ends may be `\r\n`, and a chunk can
      // end between the two: a trailing `\r` waits for the next chunk.
      const held = !done && buffer.endsWith('\r') ? '\r' : ''
      buffer =
        buffer.slice(0, buffer.length - held.length).replace(/\r\n?/g, '\n') +
        held

      let end = buffer.indexOf('\n\n')
      while (end !== -1) {
        const event = parseServerSentEvent(buffer.slice(0, end))
        buffer = buffer.slice(end + 2)
        if (event) yield event
        end = buffer.indexOf('\n\n')
      }

      if (done) {
        const event = parseServerSentEvent(buffer)
        if (event) yield event
        return
      }
    }
  } finally {
    reader.releaseLock()
  }
}

import type { Models } from '@appwrite.io/console'

/** The line a message is known by: an email's subject, a push title, an SMS's text. */
export function getMessagePreview(message: Models.Message): string | null {
  const data = message.data as {
    subject?: string
    title?: string
    content?: string
  }
  if (message.providerType === 'email' && data?.subject) return data.subject
  if (message.providerType === 'push' && data?.title) return data.title
  if (message.providerType === 'sms' && data?.content) return data.content
  return null
}

/**
 * The provider services a message was delivered through, such as `['apns']`
 * or `['appwrite', 'apns']`. Older servers don't send them, and the SDK's
 * `Models.Message` doesn't type them yet.
 */
export function getMessageProviders(message: Models.Message): string[] {
  const providers = (message as { providers?: unknown }).providers
  if (!Array.isArray(providers)) return []
  return [
    ...new Set(
      providers.filter(
        (provider): provider is string =>
          typeof provider === 'string' && provider !== '',
      ),
    ),
  ]
}

function getPushData(message: Models.Message): Record<string, unknown> {
  const data = (message.data as { data?: unknown } | undefined)?.data
  return data && typeof data === 'object'
    ? (data as Record<string, unknown>)
    : {}
}

/**
 * A push with data but no title or body. Devices don't show it; the app
 * receives the data and decides what to show, so it is sent this way on purpose.
 */
export function isDataOnlyPush(message: Models.Message): boolean {
  const data = message.data as { title?: string; body?: string } | undefined
  return (
    message.providerType === 'push' &&
    !data?.title &&
    !data?.body &&
    Object.keys(getPushData(message)).length > 0
  )
}

function readText(data: Record<string, unknown>, keys: string[]): string {
  for (const key of keys) {
    const value = data[key]
    if (typeof value === 'string' && value.trim() !== '') return value
  }
  return ''
}

const SHOWN_KEYS = 3

/**
 * A push's custom data keys on one line, in the order they were sent: the
 * first few, then how many more, as in `type, orderId, version, +1`.
 */
export function formatPushDataKeys(message: Models.Message): string {
  const keys = Object.keys(getPushData(message))
  const hidden = keys.length - SHOWN_KEYS
  return [
    ...keys.slice(0, SHOWN_KEYS),
    ...(hidden > 0 ? [`+${hidden}`] : []),
  ].join(', ')
}

/**
 * The title and text a data-only push carries for the app to show, under the
 * keys apps use for them: `title`, and `body` or `message`.
 */
export function getPushDataContent(message: Models.Message): {
  title: string
  body: string
} {
  const data = getPushData(message)
  return {
    title: readText(data, ['title']),
    body: readText(data, ['body', 'message']),
  }
}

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

/** A push's custom data on one line, as `key: value` pairs. */
export function getPushDataSummary(message: Models.Message): string {
  return Object.entries(getPushData(message))
    .map(
      ([key, value]) =>
        `${key}: ${typeof value === 'string' ? value : JSON.stringify(value)}`,
    )
    .join(' · ')
}

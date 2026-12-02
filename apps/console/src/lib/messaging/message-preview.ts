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

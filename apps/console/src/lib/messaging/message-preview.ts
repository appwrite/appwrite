import { MessagePriority, type Models } from '@appwrite.io/console'

function isMessageObject(value: unknown): value is Record<string, unknown> {
  return typeof value === 'object' && value !== null && !Array.isArray(value)
}

// The SDK exposes message.data as an object because its shape depends on the channel.
export function getMessageData(message: Pick<Models.Message, 'data'>) {
  const data = isMessageObject(message.data) ? message.data : {}
  return {
    subject: typeof data.subject === 'string' ? data.subject : '',
    content: typeof data.content === 'string' ? data.content : '',
    html: data.html === true,
    cc: data.cc,
    bcc: data.bcc,
    attachments: data.attachments,
    title: typeof data.title === 'string' ? data.title : '',
    body: typeof data.body === 'string' ? data.body : '',
    image: data.image,
    action: typeof data.action === 'string' ? data.action : '',
    icon: typeof data.icon === 'string' ? data.icon : '',
    sound: typeof data.sound === 'string' ? data.sound : '',
    color: typeof data.color === 'string' ? data.color : '',
    tag: typeof data.tag === 'string' ? data.tag : '',
    badge:
      typeof data.badge === 'number' || typeof data.badge === 'string'
        ? String(data.badge)
        : '',
    priority:
      data.priority === MessagePriority.High
        ? MessagePriority.High
        : MessagePriority.Normal,
    contentAvailable: Boolean(data.contentAvailable),
    critical: Boolean(data.critical),
    data: isMessageObject(data.data) ? data.data : {},
  }
}

/** The line a message is known by: an email's subject, a push title, an SMS's text. */
export function getMessagePreview(message: Models.Message): string | null {
  const data = getMessageData(message)
  if (message.providerType === 'email' && data.subject) return data.subject
  if (message.providerType === 'push' && data.title) return data.title
  if (message.providerType === 'sms' && data.content) return data.content
  return null
}

/**
 * A push with data but no title or body. Devices don't show it; the app
 * receives the data and decides what to show, so it is sent this way on purpose.
 */
export function isDataOnlyPush(message: Models.Message): boolean {
  const data = getMessageData(message)
  return (
    message.providerType === 'push' &&
    !data.title &&
    !data.body &&
    Object.keys(data.data).length > 0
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
  const keys = Object.keys(getMessageData(message).data)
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
  const data = getMessageData(message).data
  return {
    title: readText(data, ['title']),
    body: readText(data, ['body', 'message']),
  }
}

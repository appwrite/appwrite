import { expect, test } from 'bun:test'
import { MessagePriority } from '@appwrite.io/console'
import { getMessageData } from '@/lib/messaging/message-preview'

test('reads push options and nested data without converting custom values', () => {
  const data = getMessageData({
    data: {
      title: 'Order received',
      body: 'Ready to collect',
      badge: 0,
      priority: MessagePriority.High,
      data: { order: 12, paid: false },
    },
  })

  expect(data.title).toBe('Order received')
  expect(data.body).toBe('Ready to collect')
  expect(data.badge).toBe('0')
  expect(data.priority).toBe(MessagePriority.High)
  expect(data.data).toEqual({ order: 12, paid: false })
})

test('ignores malformed fields and keeps email content as text', () => {
  const data = getMessageData({
    data: { subject: 23, content: 'Hello', html: 'false', data: ['invalid'] },
  })

  expect(data.subject).toBe('')
  expect(data.content).toBe('Hello')
  expect(data.html).toBe(false)
  expect(data.data).toEqual({})
})

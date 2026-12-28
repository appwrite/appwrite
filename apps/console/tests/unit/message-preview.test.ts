import { expect, test } from 'bun:test'
import {
  MessagePriority,
  MessageStatus,
  type Models,
} from '@appwrite.io/console'
import {
  formatPushDataKeys,
  getMessageData,
  getMessagePreview,
  getPushDataContent,
  isDataOnlyPush,
} from '@/lib/messaging/message-preview'

const push = {
  $id: 'order',
  $createdAt: '2026-01-01T00:00:00.000Z',
  $updatedAt: '2026-01-01T00:00:00.000Z',
  providerType: 'push',
  topics: [],
  users: [],
  targets: [],
  deliveredTotal: 0,
  data: {},
  status: MessageStatus.Draft,
} satisfies Models.Message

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

test('previews custom push data when the notification has no title or body', () => {
  const message = {
    ...push,
    data: {
      data: {
        title: 'Order 12',
        body: '  ',
        message: 'Ready',
        order: 12,
        paid: false,
      },
    },
  }

  expect(isDataOnlyPush(message)).toBe(true)
  expect(getMessagePreview(message)).toBeNull()
  expect(getPushDataContent(message)).toEqual({
    title: 'Order 12',
    body: 'Ready',
  })
  expect(formatPushDataKeys(message)).toBe('title, body, message, +2')
})

test('keeps visible push titles separate from custom data', () => {
  const message = {
    ...push,
    data: {
      title: 'New order',
      data: { title: 'Internal', body: 'Paid', message: 'Fallback' },
    },
  }

  expect(isDataOnlyPush(message)).toBe(false)
  expect(getMessagePreview(message)).toBe('New order')
  expect(getPushDataContent(message)).toEqual({
    title: 'Internal',
    body: 'Paid',
  })
  expect(isDataOnlyPush(push)).toBe(false)
  expect(
    isDataOnlyPush({ ...push, data: { body: 'Ready', data: { id: 1 } } }),
  ).toBe(false)
})

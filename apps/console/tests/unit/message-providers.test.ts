import { describe, expect, test } from 'bun:test'
import type { Models } from '@appwrite.io/console'
import { getMessageProviders } from '@/lib/messaging/message-preview'

function message(fields: Record<string, unknown>): Models.Message {
  return { providerType: 'push', data: {}, ...fields } as Models.Message
}

describe('getMessageProviders', () => {
  test('reads the services a message went out through, in order', () => {
    expect(getMessageProviders(message({ providers: ['apns'] }))).toEqual([
      'apns',
    ])
    expect(
      getMessageProviders(message({ providers: ['appwrite', 'apns'] })),
    ).toEqual(['appwrite', 'apns'])
  })

  test('is empty when the server does not send them', () => {
    expect(getMessageProviders(message({}))).toEqual([])
    expect(getMessageProviders(message({ providers: [] }))).toEqual([])
    expect(getMessageProviders(message({ providers: null }))).toEqual([])
    expect(getMessageProviders(message({ providers: 'fcm' }))).toEqual([])
  })

  test('drops blanks, non-strings and repeats', () => {
    expect(
      getMessageProviders(message({ providers: ['fcm', '', 3, 'fcm'] })),
    ).toEqual(['fcm'])
  })
})

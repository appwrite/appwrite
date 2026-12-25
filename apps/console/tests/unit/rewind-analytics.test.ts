import { afterEach, beforeEach, describe, expect, test } from 'bun:test'
import { rememberRewindVisit, takeRewindSignUp } from '@/lib/rewind/analytics'

const VISIT = Date.parse('2026-12-28T10:00:00.000Z')
const MINUTE = 60_000
const DAY = 24 * 60 * MINUTE
const at = (time: number) => new Date(time).toISOString()

describe('sign-ups from Rewind', () => {
  const original = globalThis.localStorage
  beforeEach(() => {
    const values = new Map<string, string>()
    globalThis.localStorage = {
      getItem: (key: string) => values.get(key) ?? null,
      setItem: (key: string, value: string) => void values.set(key, value),
      removeItem: (key: string) => void values.delete(key),
    } as unknown as Storage
  })
  afterEach(() => {
    globalThis.localStorage = original
  })

  test('an account made after opening a shared card counts once', () => {
    rememberRewindVisit('shared-card', VISIT)
    const created = VISIT + 5 * MINUTE
    expect(takeRewindSignUp(at(created), created)).toBe('shared-card')
    expect(takeRewindSignUp(at(created), created)).toBeNull()
  })

  test('the shared card keeps the credit after Rewind opens', () => {
    rememberRewindVisit('shared-card', VISIT)
    rememberRewindVisit('rewind', VISIT + MINUTE)
    const created = VISIT + 5 * MINUTE
    expect(takeRewindSignUp(at(created), created)).toBe('shared-card')
  })

  test('signing in to an older account is not a sign-up', () => {
    rememberRewindVisit('rewind', VISIT)
    expect(takeRewindSignUp(at(VISIT - DAY), VISIT + MINUTE)).toBeNull()
  })

  test('a visit from over a week ago gets no credit', () => {
    rememberRewindVisit('shared-card', VISIT)
    const created = VISIT + 8 * DAY
    expect(takeRewindSignUp(at(created), created)).toBeNull()
  })
})

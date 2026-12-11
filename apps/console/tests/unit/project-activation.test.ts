import { afterEach, beforeEach, describe, expect, test } from 'bun:test'
import {
  PROJECT_ACTIVATION_SNOOZE_MS,
  buildProjectFirstPrompt,
  getProjectActivationSource,
  getProjectAgeBucket,
  isProjectActivated,
  isProjectActivationSnoozed,
  projectPingRealtimeEvent,
  snoozeProjectActivation,
} from '@/lib/project-activation'

class MemoryStorage {
  private values = new Map<string, string>()
  getItem(key: string) {
    return this.values.get(key) ?? null
  }
  setItem(key: string, value: string) {
    this.values.set(key, value)
  }
  removeItem(key: string) {
    this.values.delete(key)
  }
}

describe('isProjectActivated', () => {
  test('a project is activated once Cloud stamps its first request', () => {
    expect(isProjectActivated({ firstAccessedAt: '2026-12-10T09:00:00.000+00:00' })).toBe(true)
  })

  test('an empty, blank or missing stamp means no request yet', () => {
    expect(isProjectActivated({ firstAccessedAt: '' })).toBe(false)
    expect(isProjectActivated({ firstAccessedAt: '  ' })).toBe(false)
    expect(isProjectActivated({ firstAccessedAt: null })).toBe(false)
    expect(isProjectActivated({})).toBe(false)
    expect(isProjectActivated(undefined)).toBe(false)
  })
})

describe('getProjectActivationSource', () => {
  const STAMP = '2026-12-10T09:00:00.000+00:00'

  test('an SDK ping wins, then MCP, then any other request', () => {
    expect(
      getProjectActivationSource({
        firstAccessedAt: STAMP,
        pingCount: 1,
        mcpAccessedAt: STAMP,
      }),
    ).toBe('sdk')
    expect(
      getProjectActivationSource({
        firstAccessedAt: STAMP,
        pingCount: 0,
        mcpAccessedAt: STAMP,
      }),
    ).toBe('mcp')
    expect(
      getProjectActivationSource({ firstAccessedAt: STAMP, pingCount: 0 }),
    ).toBe('request')
  })

  test('has no source before the first request', () => {
    expect(getProjectActivationSource({ firstAccessedAt: '', pingCount: 1 })).toBe(
      null,
    )
  })
})

describe('buildProjectFirstPrompt', () => {
  test('is the onboarding task board on TanStack Start by default', () => {
    const prompt = buildProjectFirstPrompt({
      projectName: 'Acme',
      building: [],
      analytics: false,
      videos: false,
    })
    expect(prompt.startsWith('Build a team task board with TanStack Start')).toBe(true)
    expect(prompt).toContain('my Appwrite project "Acme"')
    expect(prompt).toContain('Deploy it on Appwrite Sites')
    expect(prompt).not.toContain('{')
    expect(prompt).not.toContain('Appwrite Analytics')
  })

  test('opens on the idea that fits what they build', () => {
    const prompt = buildProjectFirstPrompt({
      projectName: 'Acme',
      building: ['website'],
      analytics: true,
      videos: false,
    })
    expect(prompt.startsWith('Build a blog with TanStack Start')).toBe(true)
    expect(prompt).toContain('server-side rendering')
    expect(prompt).toContain('Appwrite Analytics')
  })

  test('translates each sentence before the project name goes in', () => {
    const prompt = buildProjectFirstPrompt({
      projectName: 'Acme',
      building: [],
      analytics: false,
      videos: false,
      translate: (text) => `[${text}]`,
    })
    expect(prompt.startsWith('[Build a team task board [with TanStack Start]')).toBe(
      true,
    )
    expect(prompt).toContain('"Acme"')
    expect(prompt).toContain('[Deploy it on Appwrite Sites and send me the live URL.]')
  })
})

describe('getProjectAgeBucket', () => {
  const now = Date.parse('2026-12-10T12:00:00Z')
  const ago = (ms: number) => new Date(now - ms).toISOString()
  const HOUR = 60 * 60 * 1000

  test('buckets the wait since the project was created', () => {
    expect(getProjectAgeBucket(ago(5 * 60 * 1000), now)).toBe('under-1h')
    expect(getProjectAgeBucket(ago(2 * HOUR), now)).toBe('under-1d')
    expect(getProjectAgeBucket(ago(3 * 24 * HOUR), now)).toBe('under-7d')
    expect(getProjectAgeBucket(ago(30 * 24 * HOUR), now)).toBe('over-7d')
  })

  test('treats a clock ahead of the server or a bad date as brand new', () => {
    expect(getProjectAgeBucket(ago(-HOUR), now)).toBe('under-1h')
    expect(getProjectAgeBucket('not a date', now)).toBe('under-1h')
  })
})

describe('projectPingRealtimeEvent', () => {
  test('listens for the event the first ping emits', () => {
    expect(projectPingRealtimeEvent('abc123')).toBe('projects.abc123.ping')
  })
})

describe('snooze', () => {
  const original = globalThis.window

  beforeEach(() => {
    Object.assign(globalThis, {
      window: { localStorage: new MemoryStorage() },
    })
  })

  afterEach(() => {
    Object.assign(globalThis, { window: original })
  })

  test('hides the bar for one project for 24 hours', () => {
    const now = Date.parse('2026-12-10T10:00:00Z')
    snoozeProjectActivation('a', now)

    expect(isProjectActivationSnoozed('a', now + 1)).toBe(true)
    expect(isProjectActivationSnoozed('b', now + 1)).toBe(false)
    expect(
      isProjectActivationSnoozed('a', now + PROJECT_ACTIVATION_SNOOZE_MS),
    ).toBe(false)
  })

  test('is never snoozed without a stored value', () => {
    expect(isProjectActivationSnoozed('a')).toBe(false)
  })
})

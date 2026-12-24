import { afterEach, beforeEach, describe, expect, mock, test } from 'bun:test'
import * as realAuth from '@/lib/react-query/hooks/auth'
import {
  AB_TESTS_PREFS_KEY,
  HOME_HERO_TEST,
  HOME_PRODUCTS_TEST,
} from '@/lib/ab-tests'
import {
  readVisitorAbTestPicks,
  recordVisitorAbTests,
} from '@/lib/ab-test-visitor'

const COOKIE = `theme=dark; ab_${HOME_HERO_TEST.id}=team`

/** Records the prefs a write would save, starting from `stored`. */
class PrefsWrites {
  saved: Record<string, unknown>[] = []
  constructor(private stored: Record<string, unknown>) {}
  change = async (
    build: (latest: Record<string, unknown>) => Record<string, unknown>,
  ) => {
    this.saved.push(build(this.stored))
    return undefined
  }
}

describe('recording the visitor tests a new account saw', () => {
  const originalDocument = globalThis.document
  let writes: PrefsWrites

  function useCookie(cookie: string) {
    Object.assign(globalThis, { document: { cookie } })
  }

  function useStoredPrefs(stored: Record<string, unknown>) {
    writes = new PrefsWrites(stored)
    mock.module('@/lib/react-query/hooks/auth', () => ({
      ...realAuth,
      changeAccountPrefs: writes.change,
    }))
  }

  beforeEach(() => {
    useCookie(COOKIE)
    useStoredPrefs({ organization: 'org-1' })
  })

  afterEach(() => {
    Object.assign(globalThis, { document: originalDocument })
    mock.module('@/lib/react-query/hooks/auth', () => realAuth)
  })

  test('reads only the variants its tests know', () => {
    expect(readVisitorAbTestPicks(COOKIE)).toEqual({
      [HOME_HERO_TEST.id]: 'team',
    })
    expect(readVisitorAbTestPicks(`ab_${HOME_HERO_TEST.id}=bogus`)).toEqual({})
    expect(readVisitorAbTestPicks('')).toEqual({})
  })

  test('a new account saves its variant beside its other prefs', async () => {
    await recordVisitorAbTests({
      $createdAt: new Date().toISOString(),
      prefs: {},
    })
    expect(writes.saved).toEqual([
      {
        organization: 'org-1',
        [AB_TESTS_PREFS_KEY]: JSON.stringify({ [HOME_HERO_TEST.id]: 'team' }),
      },
    ])
  })

  test('a new account saves every homepage test it saw, side by side', async () => {
    useCookie(`${COOKIE}; ab_${HOME_PRODUCTS_TEST.id}=spines`)
    const picks = {
      [HOME_HERO_TEST.id]: 'team',
      [HOME_PRODUCTS_TEST.id]: 'spines',
    }
    expect(readVisitorAbTestPicks()).toEqual(picks)
    await recordVisitorAbTests({
      $createdAt: new Date().toISOString(),
      prefs: {},
    })
    expect(writes.saved).toEqual([
      { organization: 'org-1', [AB_TESTS_PREFS_KEY]: JSON.stringify(picks) },
    ])
  })

  test('an account older than a day saves nothing', async () => {
    const createdAt = new Date(Date.now() - 2 * 24 * 60 * 60 * 1000)
    await recordVisitorAbTests({
      $createdAt: createdAt.toISOString(),
      prefs: {},
    })
    expect(writes.saved).toEqual([])
  })

  test('a browser that never saw the homepage saves nothing', async () => {
    useCookie('theme=dark')
    await recordVisitorAbTests({
      $createdAt: new Date().toISOString(),
      prefs: {},
    })
    expect(writes.saved).toEqual([])
  })

  test('an account that already saved it keeps its first variant', async () => {
    const recorded = JSON.stringify({ [HOME_HERO_TEST.id]: 'agent' })
    await recordVisitorAbTests({
      $createdAt: new Date().toISOString(),
      prefs: { [AB_TESTS_PREFS_KEY]: recorded },
    })
    expect(writes.saved).toEqual([])

    // The cached prefs were stale; the latest ones already have it.
    useStoredPrefs({ [AB_TESTS_PREFS_KEY]: recorded })
    await recordVisitorAbTests({
      $createdAt: new Date().toISOString(),
      prefs: {},
    })
    expect(writes.saved).toEqual([{ [AB_TESTS_PREFS_KEY]: recorded }])
  })
})

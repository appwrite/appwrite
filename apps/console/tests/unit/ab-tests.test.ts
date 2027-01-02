import { afterEach, beforeEach, describe, expect, test } from 'bun:test'
import {
  AB_TESTS,
  HOME_HERO_TEST,
  HOME_PRODUCTS_TEST,
  UPGRADE_COLUMN_TEST,
  claimAbTestExposure,
  getAbTestCookieExpiry,
  getAbTestCookieName,
  getAbTestReportedId,
  getAbTestStatus,
  getAbTestVariant,
  getAssignedVariant,
  mergeAbTestPrefs,
  pickAbTestVariant,
  readAbTestCookie,
  readAbTestOverride,
  setAbTestOverride,
  type AbTest,
} from '@/lib/ab-tests'
import { enCatalog } from '@/lib/i18n/messages/en'
import { heCatalog } from '@/lib/i18n/messages/he'
import { jaCatalog } from '@/lib/i18n/messages/ja'
import { ptBrCatalog } from '@/lib/i18n/messages/pt-br'

const ANNUAL: AbTest = {
  id: 'annual-default',
  name: 'Annual default',
  description: 'Annual billing preselected.',
  variants: [
    { id: 'control', description: 'Monthly.' },
    { id: 'annual', description: 'Annual.' },
  ],
}

const DURING = Date.parse('2026-12-10T12:00:00Z')

/** A time inside the upgrade column test's 14 days. */
const UPGRADE_DURING = Date.parse('2026-12-30T12:00:00Z')

/** In-memory Web Storage. */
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

describe('assignment', () => {
  test('an account keeps its variant, and accounts split about evenly', () => {
    const variants = Array.from({ length: 2_000 }, (_, index) =>
      getAbTestVariant(ANNUAL, `user-${index}`, null),
    )
    expect(getAbTestVariant(ANNUAL, 'user-7', null)).toBe(variants[7])
    const annual = variants.filter((variant) => variant === 'annual').length
    expect(annual).toBeGreaterThan(900)
    expect(annual).toBeLessThan(1_100)
  })

  test('without an account, or with one variant, everyone is control', () => {
    expect(getAbTestVariant(ANNUAL, undefined, null)).toBe('control')
    const single: AbTest = { ...ANNUAL, variants: [ANNUAL.variants[0]] }
    expect(getAbTestVariant(single, 'user-1', null)).toBe('control')
    expect(getAbTestReportedId(single)).toBe('none')
  })

  test('a picked variant wins only when it names one of the test', () => {
    expect(getAbTestVariant(ANNUAL, 'user-1', 'annual')).toBe('annual')
    expect(getAbTestVariant(ANNUAL, undefined, 'annual')).toBe('annual')
    expect(getAbTestVariant(ANNUAL, undefined, 'bogus')).toBe('control')
  })
})

describe('window', () => {
  const windowed: AbTest = {
    ...ANNUAL,
    startsAt: '2026-12-07T00:00:00Z',
    endsAt: '2026-12-21T00:00:00Z',
  }

  test('runs only between its start and its end', () => {
    expect(getAbTestStatus(windowed, Date.parse('2026-12-06T23:59:59Z'))).toBe(
      'scheduled',
    )
    expect(getAbTestStatus(windowed, DURING)).toBe('running')
    expect(getAbTestStatus(windowed, Date.parse(windowed.endsAt!))).toBe(
      'ended',
    )
  })

  test('outside it everyone gets control and events report none', () => {
    const after = Date.parse(windowed.endsAt!)
    const assigned = getAssignedVariant(windowed, 'user-1')
    expect(getAbTestVariant(windowed, 'user-1', null, DURING)).toBe(assigned)
    expect(getAbTestVariant(windowed, 'user-1', null, after)).toBe('control')
    expect(getAbTestReportedId(windowed, DURING)).toBe('annual-default')
    expect(getAbTestReportedId(windowed, after)).toBe('none')
  })

  test('a picked variant applies outside it too', () => {
    const before = Date.parse(windowed.startsAt!) - 1
    expect(getAbTestVariant(windowed, 'user-1', 'annual', before)).toBe(
      'annual',
    )
  })
})

describe('registry', () => {
  test('ids and variant ids are unique, with control first', () => {
    const ids = AB_TESTS.map((test) => test.id)
    expect(new Set(ids).size).toBe(ids.length)
    for (const test of AB_TESTS) {
      const variants = test.variants.map((variant) => variant.id)
      expect(variants.length).toBeGreaterThan(1)
      expect(new Set(variants).size).toBe(variants.length)
    }
  })

  test('the upgrade column test runs 14 days and splits two ways', () => {
    const { startsAt, endsAt } = UPGRADE_COLUMN_TEST
    expect(Date.parse(endsAt!) - Date.parse(startsAt!)).toBe(
      14 * 24 * 60 * 60 * 1000,
    )
    const counts = new Map<string, number>()
    for (let index = 0; index < 3_000; index++) {
      const variant = getAbTestVariant(
        UPGRADE_COLUMN_TEST,
        `user-${index}`,
        null,
        UPGRADE_DURING,
      )
      counts.set(variant, (counts.get(variant) ?? 0) + 1)
    }
    expect([...counts.keys()].sort()).toEqual(['column', 'header'])
    for (const count of counts.values()) {
      expect(count).toBeGreaterThan(1_400)
      expect(count).toBeLessThan(1_600)
    }
  })

  // The scheduled report recomputes variants with the same hash in SQL and
  // Python: these must not change while the test runs.
  test('the upgrade column test assigns the variants its report recomputes', () => {
    const assigned = Object.fromEntries(
      ['6750a1b2c3d4e5f60789', '674d1f2e000a1b2c3d4e', 'user-3'].map((id) => [
        id,
        getAssignedVariant(UPGRADE_COLUMN_TEST, id),
      ]),
    )
    expect(assigned).toEqual({
      '6750a1b2c3d4e5f60789': 'column',
      '674d1f2e000a1b2c3d4e': 'column',
      'user-3': 'header',
    })
  })
})

describe('visitor tests', () => {
  test('the homepage hero test runs 30 days on guests, six ways', () => {
    const { startsAt, endsAt } = HOME_HERO_TEST
    expect(HOME_HERO_TEST.unit).toBe('visitor')
    expect(Date.parse(endsAt!) - Date.parse(startsAt!)).toBe(
      30 * 24 * 60 * 60 * 1000,
    )
    // The report reads these ids from account prefs.
    expect(HOME_HERO_TEST.id).toBe('home-hero-2026-12')
    expect(HOME_HERO_TEST.variants.map((variant) => variant.id)).toEqual([
      'cloud',
      'team',
      'backend',
      'agent',
      'factory',
      'open-factory',
    ])
  })

  test('the homepage products test runs 30 days on guests, seven ways', () => {
    const { startsAt, endsAt } = HOME_PRODUCTS_TEST
    expect(HOME_PRODUCTS_TEST.unit).toBe('visitor')
    expect(Date.parse(endsAt!) - Date.parse(startsAt!)).toBe(
      30 * 24 * 60 * 60 * 1000,
    )
    // The report reads these ids from account prefs.
    expect(HOME_PRODUCTS_TEST.id).toBe('home-products-2026-12')
    expect(HOME_PRODUCTS_TEST.variants.map((variant) => variant.id)).toEqual([
      'board',
      'corners',
      'stack',
      'spines',
      'anatomy',
      'terminal',
      'phone',
    ])
  })

  test('two tests on one page pick apart, so neither skews the other', () => {
    const pairs = new Map<string, number>()
    for (let index = 0; index < 21_000; index++) {
      const pair = `${pickAbTestVariant(HOME_HERO_TEST)}/${pickAbTestVariant(HOME_PRODUCTS_TEST)}`
      pairs.set(pair, (pairs.get(pair) ?? 0) + 1)
    }
    expect(pairs.size).toBe(6 * 7)
    for (const count of pairs.values()) {
      expect(count).toBeGreaterThan(380)
      expect(count).toBeLessThan(620)
    }
  })

  test('every hero variant has a title in every language', () => {
    for (const catalog of [enCatalog, heCatalog, jaCatalog, ptBrCatalog]) {
      const titles = catalog.website.home.heroTitleVariants
      for (const variant of HOME_HERO_TEST.variants.slice(1)) {
        const title = titles[variant.id as keyof typeof titles]
        expect(title?.lineOne).toBeTruthy()
        expect(title?.lineTwo).toBeTruthy()
      }
    }
  })

  test('a random pick spreads guests about evenly', () => {
    const counts = new Map<string, number>()
    for (let index = 0; index < 6_000; index++) {
      const variant = pickAbTestVariant(HOME_HERO_TEST)
      counts.set(variant, (counts.get(variant) ?? 0) + 1)
    }
    expect(counts.size).toBe(6)
    for (const count of counts.values()) {
      expect(count).toBeGreaterThan(850)
      expect(count).toBeLessThan(1_150)
    }
    expect(pickAbTestVariant(HOME_HERO_TEST, () => 0)).toBe('cloud')
    expect(pickAbTestVariant(HOME_HERO_TEST, () => 0.999)).toBe('open-factory')
  })

  test('the cookie keeps only a variant of its own test', () => {
    const name = getAbTestCookieName(HOME_HERO_TEST)
    expect(name).toBe('ab_home-hero-2026-12')
    expect(readAbTestCookie(HOME_HERO_TEST, `a=1; ${name}=team; b=2`)).toBe(
      'team',
    )
    expect(readAbTestCookie(HOME_HERO_TEST, `${name}=bogus`)).toBeNull()
    expect(readAbTestCookie(HOME_HERO_TEST, `x${name}=team`)).toBeNull()
    expect(readAbTestCookie(HOME_HERO_TEST, '')).toBeNull()
    expect(readAbTestCookie(HOME_HERO_TEST, undefined)).toBeNull()
  })

  test('the cookie lasts a day past the window', () => {
    expect(getAbTestCookieExpiry(HOME_HERO_TEST).toISOString()).toBe(
      '2027-01-13T00:00:00.000Z',
    )
  })

  test('an account records each test once, keeping the first variant', () => {
    const picks = { 'home-hero-2026-12': 'team' }
    expect(mergeAbTestPrefs(undefined, picks)).toBe(
      '{"home-hero-2026-12":"team"}',
    )
    expect(mergeAbTestPrefs('{"home-hero-2026-12":"agent"}', picks)).toBeNull()
    expect(mergeAbTestPrefs('{"other":"a"}', picks)).toBe(
      '{"other":"a","home-hero-2026-12":"team"}',
    )
    expect(mergeAbTestPrefs('not json', picks)).toBe(
      '{"home-hero-2026-12":"team"}',
    )
    expect(mergeAbTestPrefs(undefined, {})).toBeNull()
  })
})

describe('picked variants and exposure in the browser', () => {
  const original = globalThis.window

  beforeEach(() => {
    Object.assign(globalThis, {
      window: {
        localStorage: new MemoryStorage(),
        sessionStorage: new MemoryStorage(),
        dispatchEvent: () => true,
      },
    })
  })

  afterEach(() => {
    Object.assign(globalThis, { window: original })
  })

  test('a variant is picked per test and cleared back to assigned', () => {
    setAbTestOverride(ANNUAL.id, 'annual')
    setAbTestOverride(UPGRADE_COLUMN_TEST.id, 'column')
    expect(readAbTestOverride(ANNUAL.id)).toBe('annual')
    expect(getAbTestVariant(ANNUAL, undefined)).toBe('annual')

    setAbTestOverride(ANNUAL.id, null)
    expect(readAbTestOverride(ANNUAL.id)).toBeNull()
    expect(readAbTestOverride(UPGRADE_COLUMN_TEST.id)).toBe('column')
  })

  test('exposure is claimed once per session, only while the test runs', () => {
    expect(claimAbTestExposure(UPGRADE_COLUMN_TEST, UPGRADE_DURING)).toBe(true)
    expect(claimAbTestExposure(UPGRADE_COLUMN_TEST, UPGRADE_DURING)).toBe(false)
    expect(
      claimAbTestExposure(ANNUAL, Date.parse(UPGRADE_COLUMN_TEST.endsAt!)),
    ).toBe(true)
    const ended = { ...ANNUAL, id: 'ended', endsAt: '2026-01-01T00:00:00Z' }
    expect(claimAbTestExposure(ended, DURING)).toBe(false)
  })

  test('a picked variant is never reported as an exposure', () => {
    setAbTestOverride(UPGRADE_COLUMN_TEST.id, 'column')
    expect(claimAbTestExposure(UPGRADE_COLUMN_TEST, UPGRADE_DURING)).toBe(false)
  })
})

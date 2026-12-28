import { afterAll, beforeAll, describe, expect, mock, test } from 'bun:test'
import * as realProfiles from '@/lib/console-profiles'
import { setCookieConsentState } from '@/lib/cookie-consent/consent-state'

// Module mocks outlive this file: fall back to the real profile afterwards.
// Copied first, since the namespace then resolves to the mock.
const profiles = { ...realProfiles }
let cloud = false
mock.module('@/lib/console-profiles', () => ({
  ...profiles,
  isCloudProfile: (...args: Parameters<typeof profiles.isCloudProfile>) =>
    cloud || profiles.isCloudProfile(...args),
}))

const { loadXAdsPixel, measureXAds } = await import('@/lib/x-ads')

/** Fake page: its URL and the scripts it loaded. */
class Page {
  href = ''
  scripts: string[] = []
}

describe('the X pixel on a page whose URL carries a link credential', () => {
  const originalWindow = globalThis.window
  const originalDocument = globalThis.document
  const page = new Page()

  beforeAll(() => {
    cloud = true
    setCookieConsentState({
      resolved: true,
      bannerRequired: false,
      analyticsGranted: true,
    })
    Object.assign(globalThis, {
      window: {
        get location() {
          return { href: page.href }
        },
      },
      document: {
        createElement: () => ({ src: '', async: false }),
        head: {
          appendChild: (script: { src: string }) => {
            page.scripts.push(script.src)
          },
        },
      },
    })
  })

  afterAll(() => {
    cloud = false
    setCookieConsentState({
      resolved: false,
      bannerRequired: false,
      analyticsGranted: false,
    })
    Object.assign(globalThis, {
      window: originalWindow,
      document: originalDocument,
    })
  })

  test('waits until the Console leaves the credential URL', () => {
    page.href = 'https://cloud.appwrite.io/join?userId=u1&secret=abc'
    loadXAdsPixel()
    measureXAds('signUp', { id: 'signup_u1' })
    expect(page.scripts).toEqual([])
    expect(globalThis.window.twq).toBeUndefined()

    page.href = 'https://cloud.appwrite.io/organizations/o1'
    loadXAdsPixel()
    expect(page.scripts).toEqual(['https://static.ads-twitter.com/uwt.js'])
    expect(globalThis.window.twq?.queue).toEqual([['config', 'o798a']])
  })

  test('drops conversions while a credential URL is open', () => {
    page.href = 'https://cloud.appwrite.io/verify-email?userId=u1&secret=abc'
    measureXAds('signUp', { id: 'signup_u1' })
    expect(globalThis.window.twq?.queue).toEqual([['config', 'o798a']])

    page.href = 'https://cloud.appwrite.io/organizations/o1'
    measureXAds('signUp', { id: 'signup_u1' })
    expect(globalThis.window.twq?.queue).toEqual([
      ['config', 'o798a'],
      ['event', 'tw-o798a-qj2mg', { conversion_id: 'signup_u1' }],
    ])
  })
})

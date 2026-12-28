import { afterAll, beforeAll, describe, expect, mock, test } from 'bun:test'
import { GlobalRegistrator } from '@happy-dom/global-registrator'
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
const { measureOpenAiAdsRegistrationCompleted } =
  await import('@/lib/openai-ads')
const { pageUrlWithoutCredential } = await import('@/lib/url-credentials')

const PENDING_REGISTRATION_KEY = 'console.openaiAds.pendingRegistrationUserId'
const X_PIXEL_SRC = 'https://static.ads-twitter.com/uwt.js'

function visit(path: string) {
  window.history.replaceState(null, '', path)
}

function loadedScripts(): string[] {
  return Array.from(document.querySelectorAll('script[src]'), (script) =>
    script.getAttribute('src'),
  ).filter((src): src is string => src !== null)
}

describe('ads pixels on a page whose URL carries a link credential', () => {
  beforeAll(() => {
    GlobalRegistrator.register({
      url: 'https://cloud.appwrite.io/',
      settings: {
        disableJavaScriptEvaluation: true,
        disableJavaScriptFileLoading: true,
      },
    })
    cloud = true
    setCookieConsentState({
      resolved: true,
      bannerRequired: false,
      analyticsGranted: true,
    })
  })

  afterAll(async () => {
    cloud = false
    setCookieConsentState({
      resolved: false,
      bannerRequired: false,
      analyticsGranted: false,
    })
    await GlobalRegistrator.unregister()
  })

  test('waits until the Console leaves the credential URL', () => {
    visit('/join?userId=u1&secret=abc')
    loadXAdsPixel()
    measureXAds('signUp', { id: 'signup_u1' })
    expect(loadedScripts()).toEqual([])
    expect(window.twq).toBeUndefined()

    visit('/organizations/o1')
    loadXAdsPixel()
    expect(loadedScripts()).toEqual([X_PIXEL_SRC])
    expect(window.twq?.queue).toEqual([['config', 'o798a']])
  })

  test('drops conversions while a credential URL is open', () => {
    visit('/verify-email?userId=u1&secret=abc')
    measureXAds('signUp', { id: 'signup_u1' })
    expect(window.twq?.queue).toEqual([['config', 'o798a']])

    visit('/organizations/o1')
    measureXAds('signUp', { id: 'signup_u1' })
    expect(window.twq?.queue).toEqual([
      ['config', 'o798a'],
      ['event', 'tw-o798a-qj2mg', { conversion_id: 'signup_u1' }],
    ])
  })

  test('queues the OpenAI registration conversion while a credential URL is open', () => {
    const sent: unknown[][] = []
    window.oaiq = Object.assign((...args: unknown[]) => sent.push(args), {
      q: [] as unknown[][],
    })

    visit('/verify-email?userId=u2&secret=abc')
    measureOpenAiAdsRegistrationCompleted('u2')
    expect(sent).toEqual([])
    expect(sessionStorage.getItem(PENDING_REGISTRATION_KEY)).toBe('u2')
  })

  test('holds a send until the Console leaves the credential URL', async () => {
    const ticks: (() => void)[] = []
    const realSetInterval = window.setInterval
    window.setInterval = ((tick: () => void) => {
      ticks.push(tick)
      return 1
    }) as typeof window.setInterval

    try {
      visit('/organizations/o1')
      let sent = false
      await pageUrlWithoutCredential().then(() => (sent = true))
      expect(sent).toBe(true)
      expect(ticks).toHaveLength(0)

      visit('/join?userId=u1&secret=abc')
      sent = false
      const waiting = pageUrlWithoutCredential().then(() => (sent = true))
      expect(ticks).toHaveLength(1)
      ticks[0]()
      await Promise.resolve()
      expect(sent).toBe(false)

      visit('/organizations/o1')
      ticks[0]()
      await waiting
      expect(sent).toBe(true)
    } finally {
      window.setInterval = realSetInterval
    }
  })
})

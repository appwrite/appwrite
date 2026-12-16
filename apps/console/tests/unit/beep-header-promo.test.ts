import { describe, expect, it } from 'bun:test'
import {
  BEEP_HEADER_PROMO_BANNER_ID,
  getConsoleBannerById,
  getConsoleBannerScheduleStatus,
} from '@/lib/console-banners/catalog'
import {
  beepHeaderRestingAngle,
  isBeepHeaderPromoVisible,
  usesBeep,
} from '@/lib/console-banners/beep-header-promo'
import {
  BEEP_APP_STORE_URL,
  BEEP_GOOGLE_PLAY_URL,
  BEEP_INSTALL_URL,
  BEEP_PRODUCT_PATH,
  getBeepInstallUrl,
  isMacUserAgent,
} from '@/lib/notifications/beep-links'

const DURING = new Date('2026-12-15T12:00:00Z')

describe('Beep header promo', () => {
  const banner = getConsoleBannerById(BEEP_HEADER_PROMO_BANNER_ID)!

  it('runs for three weeks, 11 through 31 Dec 2026', () => {
    expect(
      getConsoleBannerScheduleStatus(banner, new Date('2026-12-10T23:59:59Z')),
    ).toBe('upcoming')
    expect(
      getConsoleBannerScheduleStatus(banner, new Date('2026-12-11T00:00:00Z')),
    ).toBe('active')
    expect(
      getConsoleBannerScheduleStatus(
        banner,
        new Date('2026-12-31T23:59:59.999Z'),
      ),
    ).toBe('active')
    expect(
      getConsoleBannerScheduleStatus(banner, new Date('2027-01-01T00:00:00Z')),
    ).toBe('expired')
    expect(banner.endMs! + 1 - banner.startMs!).toBe(21 * 24 * 60 * 60 * 1000)
  })

  it('shows on Cloud during its run', () => {
    expect(
      isBeepHeaderPromoVisible({
        preview: false,
        dismissed: false,
        usesBeep: false,
        now: DURING,
        cloud: true,
      }),
    ).toBe(true)
  })

  it('hides once dismissed, on self-hosted, and outside its run', () => {
    const base = {
      preview: false,
      dismissed: false,
      usesBeep: false,
      now: DURING,
      cloud: true,
    }
    expect(isBeepHeaderPromoVisible({ ...base, dismissed: true })).toBe(false)
    expect(isBeepHeaderPromoVisible({ ...base, cloud: false })).toBe(false)
    expect(
      isBeepHeaderPromoVisible({
        ...base,
        now: new Date('2027-01-02T12:00:00Z'),
      }),
    ).toBe(false)
  })

  it('never shows to someone who already gets Beep pushes', () => {
    expect(
      isBeepHeaderPromoVisible({
        preview: false,
        dismissed: false,
        usesBeep: true,
        now: DURING,
        cloud: true,
      }),
    ).toBe(false)
  })

  it('shows in a debug preview whatever else holds', () => {
    expect(
      isBeepHeaderPromoVisible({
        preview: true,
        dismissed: true,
        usesBeep: true,
        now: new Date('2027-03-01T00:00:00Z'),
        cloud: false,
      }),
    ).toBe(true)
  })
})

describe('usesBeep', () => {
  it('is true only with a push target on the account', () => {
    expect(usesBeep(undefined)).toBe(false)
    expect(usesBeep({ targets: [] })).toBe(false)
    expect(usesBeep({ targets: [{ providerType: 'email' }] })).toBe(false)
    expect(
      usesBeep({
        targets: [{ providerType: 'email' }, { providerType: 'push' }],
      }),
    ).toBe(true)
  })
})

describe('beepHeaderRestingAngle', () => {
  it('settles at a different small tilt each burst and wraps around', () => {
    const angles = Array.from({ length: 8 }, (_, i) =>
      beepHeaderRestingAngle(i),
    )
    expect(new Set(angles).size).toBe(8)
    for (const angle of angles) expect(Math.abs(angle)).toBeLessThanOrEqual(8)
    expect(beepHeaderRestingAngle(8)).toBe(beepHeaderRestingAngle(0))
  })
})

describe('getBeepInstallUrl', () => {
  const IPHONE =
    'Mozilla/5.0 (iPhone; CPU iPhone OS 18_2 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/18.2 Mobile/15E148 Safari/604.1'
  const IPAD =
    'Mozilla/5.0 (iPad; CPU OS 17_6 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/17.6 Mobile/15E148 Safari/604.1'
  const ANDROID =
    'Mozilla/5.0 (Linux; Android 15; Pixel 9) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Mobile Safari/537.36'
  const MAC =
    'Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/18.2 Safari/605.1.15'

  it('sends iPhone and iPad to the App Store', () => {
    expect(getBeepInstallUrl(IPHONE)).toBe(BEEP_APP_STORE_URL)
    expect(getBeepInstallUrl(IPAD)).toBe(BEEP_APP_STORE_URL)
  })

  it('sends Android to Google Play', () => {
    expect(getBeepInstallUrl(ANDROID)).toBe(BEEP_GOOGLE_PLAY_URL)
  })

  it('sends an iPad that says it is a Mac to the App Store', () => {
    // iPadOS Safari sends a Mac user agent; its touch screen gives it away.
    expect(isMacUserAgent(MAC)).toBe(true)
    expect(getBeepInstallUrl(MAC, 5)).toBe(BEEP_APP_STORE_URL)
  })

  it('sends a computer to the Beep page', () => {
    expect(getBeepInstallUrl(MAC)).toBe(BEEP_PRODUCT_PATH)
    expect(getBeepInstallUrl(MAC, 0)).toBe(BEEP_PRODUCT_PATH)
    expect(getBeepInstallUrl('')).toBe(BEEP_PRODUCT_PATH)
    expect(getBeepInstallUrl(null)).toBe(BEEP_PRODUCT_PATH)
    expect(isMacUserAgent(IPHONE)).toBe(false)
    expect(isMacUserAgent(ANDROID)).toBe(false)
  })

  it('is what the QR code encodes', () => {
    expect(BEEP_INSTALL_URL).toBe('https://appwrite.io/beep')
  })
})

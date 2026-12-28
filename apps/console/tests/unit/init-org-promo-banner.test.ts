import { describe, expect, test } from 'bun:test'
import { getInitOrgPromoBannerContent } from '@/lib/init/org-promo-banner'
import { INIT_MOCK_DAY_BEFORE } from '@/lib/init/mock-current-day'

const INIT_5 = 'init-nov-2026'
const WEEK_BEFORE_INIT_5 = new Date('2026-11-23T12:00:00Z')

function init5Banner(currentDay: number) {
  return getInitOrgPromoBannerContent({
    now: WEEK_BEFORE_INIT_5,
    currentDay,
    activeEventId: INIT_5,
  })
}

describe('Init org promo banner', () => {
  test('promotes Init 5 as upcoming in production before day 1', () => {
    const banner = getInitOrgPromoBannerContent({
      now: WEEK_BEFORE_INIT_5,
      currentDay: INIT_MOCK_DAY_BEFORE,
      activeEventId: null,
    })
    expect(banner?.eventId).toBe(INIT_5)
    expect(banner?.phase).toBe('before')
  })

  test('previews Init 5 as upcoming before day 1', () => {
    const banner = init5Banner(INIT_MOCK_DAY_BEFORE)
    expect(banner?.eventId).toBe(INIT_5)
    expect(banner?.phase).toBe('before')
    expect(banner?.message).toContain('biggest Init ever')
    expect(banner?.cta.to).toBe('/init')
  })

  test("leads with today's launch while Init 5 is live", () => {
    const banner = init5Banner(2)
    expect(banner?.phase).toBe('during')
    expect(banner?.day).toBe(2)
    expect(banner?.message).toBe('Introducing Appwrite Videos')
    expect(banner?.badgeLabel).toBe('Live')
  })

  test('names "One more thing" instead of day 6', () => {
    const banner = init5Banner(6)
    expect(banner?.phase).toBe('during')
    expect(banner?.day).toBe(6)
    expect(banner?.dayLabel).toBe('One more thing')
    expect(banner?.message).toBe("What's next for TablesDB")
  })

  test('switches to the recap after One more thing', () => {
    const banner = getInitOrgPromoBannerContent({
      now: new Date('2026-12-06T12:00:00Z'),
      currentDay: 7,
      activeEventId: INIT_5,
    })
    expect(banner?.phase).toBe('after')
    expect(banner?.message).toBe(
      'Init 5 is a wrap. Explore every launch from the week.',
    )
    expect(banner?.cta.label).toBe('View recap')
  })

  test('shows the recap when "after the event" is picked before the dates', () => {
    expect(init5Banner(7)?.phase).toBe('after')
  })

  test('hides the banner a day after the recap starts', () => {
    expect(init5Banner(8)).toBeNull()
  })

  test('shows no banner on the default day once Init 5 is closed', () => {
    expect(
      getInitOrgPromoBannerContent({
        now: new Date('2026-12-14T12:00:00Z'),
        activeEventId: null,
      }),
    ).toBeNull()
  })
})

import type { AnalyticsActionId } from '@/lib/analytics-actions'
import type {
  ConsoleBannerCardAspectRatio,
  ConsoleBannerCardSize,
} from '@/lib/console-banners/floating-card-layout'
import { START_PLAN_ELIGIBLE_COUNTRIES } from '@/lib/pricing/start-plan'
import { REWIND_END_MS } from '@/lib/rewind/schedule'

export type ConsoleBannerScope = 'project' | 'console'
export type ConsoleBannerPlacement =
  | 'header'
  | 'bottom-left'
  | 'fullscreen'
  | 'overlay'
  /** Card anchored to a header control, such as the Connect button. */
  | 'popover'

export type ConsoleBannerDefinition = {
  id: string
  title: string
  scope: ConsoleBannerScope
  placement?: ConsoleBannerPlacement
  /** Bottom-left floating card width variant (`large` = 300px max width). */
  cardSize?: ConsoleBannerCardSize
  /** When `square`, fixed 1:1 card (prefer explicit layout on one-off promos). */
  cardAspectRatio?: ConsoleBannerCardAspectRatio
  /** Inclusive start (UTC ms). */
  startMs: number
  /** Inclusive end (UTC ms). */
  endMs: number
  /** When true, only shown on cloud profile. */
  cloudOnly?: boolean
  /**
   * ISO 3166-1 alpha-2 countries that can see this banner.
   * Omit or leave empty for every country.
   */
  countries?: readonly string[]
  /** CTA analytics action id (`data-analytics` / Plausible event). */
  event?: AnalyticsActionId
}

/** Stable id stored in `console.dismissedBanners` user prefs. */
export const PRODUCT_HUNT_BANNER_ID = 'product-hunt-2026-09-16'
export const POSTGRES_PROMO_BANNER_ID = 'postgres-promo-2026'
export const START_PROMO_BANNER_ID = 'start-promo-india-2026-09'
export const START_EXPANSION_PROMO_BANNER_ID = 'start-promo-expansion-2026-10'
export const START_DECEMBER_PROMO_BANNER_ID = 'start-promo-expansion-2026-12'
export const INIT_RECAP_PROMO_BANNER_ID = 'init-recap-promo-2026-09'
export const NATIVE_OAUTH_PROMO_BANNER_ID = 'native-oauth-promo-2026-09'
export const FIREWALL_PROMO_BANNER_ID = 'firewall-promo-2026-09'
export const FIREWALL_SPIDER_PROMO_BANNER_ID = 'firewall-spider-promo-2026-10'
export const GITHUB_STAR_WIZARD_BANNER_ID = 'github-star-wizard-2026'
export const MCP1_LAUNCH_BANNER_ID = 'mcp1-launch-2026-11'
/** Terraform provider card under the project header's Connect button. */
export const TERRAFORM_PROMO_BANNER_ID = 'terraform-promo-2026-12'
/** Appwrite Beep promotion at the foot of the notifications popover. */
export const BEEP_PROMO_BANNER_ID = 'beep-promo-2026-11'
/** A small phone in the console header that buzzes, promoting Appwrite Beep. */
export const BEEP_HEADER_PROMO_BANNER_ID = 'beep-header-promo-2026-12'
/** Asks long-standing customers, on any plan, about the 2027 roadmap. */
export const ROADMAP_FEEDBACK_BANNER_ID = 'roadmap-feedback-2026-12'
/** GPU compute for video renditions, on a video's Renditions page. */
export const VIDEOS_GPU_BANNER_ID = 'videos-gpu-renditions-2026-11'
/** Header strip that opens Appwrite Rewind, the 2026 year in review. */
export const REWIND_PROMO_BANNER_ID = 'rewind-2026-12'
export const HALLOWEEN_BANNER_ID = 'halloween-2026-10'
export const HANUKKAH_BANNER_ID = 'hanukkah-2026-12'
export const CHRISTMAS_BANNER_ID = 'christmas-2026-12'
export const FOURTH_OF_JULY_BANNER_ID = 'fourth-of-july-2027-07'

/** Countries where Halloween is widely celebrated. */
export const HALLOWEEN_BANNER_COUNTRIES = [
  'US',
  'CA',
  'MX',
  'PR',
  'IE',
  'GB',
  'IM',
  'JE',
  'GG',
  'AU',
  'NZ',
  'DE',
  'NL',
  'BE',
  'JP',
  'KR',
  'PH',
] as const

/** Hanukkah decorations are Israel-only. */
export const HANUKKAH_BANNER_COUNTRIES = ['IL'] as const

/** US and territories for Independence Day. */
export const FOURTH_OF_JULY_BANNER_COUNTRIES = [
  'US',
  'PR',
  'GU',
  'VI',
  'AS',
  'MP',
] as const

export const START_PROMO_BANNER_COUNTRIES = START_PLAN_ELIGIBLE_COUNTRIES

/** Appwrite Start regional promo for the launch countries (IN, NP, NG, PK), inclusive UTC. */
export const START_PROMO_BANNER_START_MS = Date.UTC(2026, 8, 21, 0, 0, 0, 0)
export const START_PROMO_BANNER_END_MS = Date.UTC(2026, 10, 29, 23, 59, 59, 999)

/**
 * Appwrite Start in 15 more countries: fourteen days from 31 Oct 2026
 * (inclusive, UTC). Each country gets its own copy and landmark.
 */
export const START_EXPANSION_PROMO_BANNER_START_MS = Date.UTC(
  2026,
  9,
  31,
  0,
  0,
  0,
  0,
)
export const START_EXPANSION_PROMO_BANNER_END_MS = Date.UTC(
  2026,
  10,
  13,
  23,
  59,
  59,
  999,
)

/**
 * Appwrite Start in 17 more countries: fourteen days from 8 Dec 2026
 * (inclusive, UTC), the day the plan opens there. Each country gets its own
 * copy and landmark.
 */
export const START_DECEMBER_PROMO_BANNER_START_MS = Date.UTC(
  2026,
  11,
  8,
  0,
  0,
  0,
  0,
)
export const START_DECEMBER_PROMO_BANNER_END_MS = Date.UTC(
  2026,
  11,
  21,
  23,
  59,
  59,
  999,
)

/**
 * Product Hunt launch day: 16 Sep 2026, start of day through end of day Pacific Time
 * (PDT, UTC-7). Inclusive start, inclusive end.
 */
export const PRODUCT_HUNT_BANNER_START_MS = new Date(
  '2026-09-16T00:00:00.000-07:00',
).getTime()
export const PRODUCT_HUNT_BANNER_END_MS = new Date(
  '2026-09-16T23:59:59.999-07:00',
).getTime()

/**
 * Postgres promo resumes after Product Hunt (17 Sep 2026, start of day Pacific)
 * and runs through the rest of the week (Sun 20 Sep 2026, end of day Pacific).
 * Inclusive start, inclusive end.
 */
export const POSTGRES_PROMO_BANNER_START_MS = new Date(
  '2026-09-17T00:00:00.000-07:00',
).getTime()
export const POSTGRES_PROMO_BANNER_END_MS = new Date(
  '2026-09-20T23:59:59.999-07:00',
).getTime()

/**
 * Init recap floating promo: after Init week through end of week (Sun 13 Sep 2026 UTC).
 */
export const INIT_RECAP_PROMO_BANNER_START_MS = Date.UTC(2026, 8, 5, 0, 0, 0, 0)
export const INIT_RECAP_PROMO_BANNER_END_MS = Date.UTC(
  2026,
  8,
  13,
  23,
  59,
  59,
  999,
)

/**
 * Native OAuth project promo: seven days from launch (inclusive, UTC).
 */
export const NATIVE_OAUTH_PROMO_BANNER_START_MS = Date.UTC(
  2026,
  8,
  24,
  0,
  0,
  0,
  0,
)
export const NATIVE_OAUTH_PROMO_BANNER_END_MS = Date.UTC(
  2026,
  8,
  30,
  23,
  59,
  59,
  999,
)

/**
 * Firewall fullscreen takeover: retired early in favour of the spider promo
 * (inclusive, UTC).
 */
export const FIREWALL_PROMO_BANNER_START_MS = Date.UTC(2026, 8, 29, 0, 0, 0, 0)
export const FIREWALL_PROMO_BANNER_END_MS = Date.UTC(
  2026,
  9,
  1,
  23,
  59,
  59,
  999,
)

/**
 * Firewall spider overlay: seven days starting the day after the fullscreen
 * takeover was retired, so the two Firewall promos never run together
 * (inclusive, UTC).
 */
export const FIREWALL_SPIDER_PROMO_BANNER_START_MS = Date.UTC(
  2026,
  9,
  2,
  0,
  0,
  0,
  0,
)
export const FIREWALL_SPIDER_PROMO_BANNER_END_MS = Date.UTC(
  2026,
  9,
  8,
  23,
  59,
  59,
  999,
)

/**
 * GitHub star wizard: evergreen (no campaign end), gated by visit-day
 * tracking in `console.githubStarVisitDays` rather than by schedule
 * (inclusive, UTC).
 */
export const GITHUB_STAR_WIZARD_START_MS = Date.UTC(2026, 10, 2, 0, 0, 0, 0)
export const GITHUB_STAR_WIZARD_END_MS = Date.UTC(2099, 11, 31, 23, 59, 59, 999)

/** MCP1 launch: three days from launch day, 9–11 Nov 2026 (inclusive, UTC). */
export const MCP1_LAUNCH_BANNER_START_MS = Date.UTC(2026, 10, 9, 0, 0, 0, 0)
export const MCP1_LAUNCH_BANNER_END_MS = Date.UTC(2026, 10, 11, 23, 59, 59, 999)

/** Terraform provider promo: Mon 14 through Sun 20 Dec 2026 (inclusive, UTC). */
export const TERRAFORM_PROMO_BANNER_START_MS = Date.UTC(2026, 11, 14, 0, 0, 0, 0)
export const TERRAFORM_PROMO_BANNER_END_MS = Date.UTC(
  2026,
  11,
  20,
  23,
  59,
  59,
  999,
)

/**
 * Beep header phone: three weeks, Fri 11 through Thu 31 Dec 2026 (inclusive,
 * UTC). The holiday lights hang off the header's edge, so they share it.
 */
export const BEEP_HEADER_PROMO_BANNER_START_MS = Date.UTC(2026, 11, 11, 0, 0, 0, 0)
export const BEEP_HEADER_PROMO_BANNER_END_MS = Date.UTC(
  2026,
  11,
  31,
  23,
  59,
  59,
  999,
)

/**
 * 2027 roadmap feedback: one month, Thu 17 Dec 2026 through Sun 17 Jan 2027
 * (inclusive, UTC), while next year's plan is still open.
 */
export const ROADMAP_FEEDBACK_BANNER_START_MS = Date.UTC(
  2026,
  11,
  17,
  0,
  0,
  0,
  0,
)
export const ROADMAP_FEEDBACK_BANNER_END_MS = Date.UTC(
  2027,
  0,
  17,
  23,
  59,
  59,
  999,
)

/**
 * Halloween console decorations (header cobwebs, sidebar scene, terminal tape).
 * Seven days ending on Halloween (inclusive, UTC).
 */
export const HALLOWEEN_BANNER_START_MS = Date.UTC(2026, 9, 25, 0, 0, 0, 0)
export const HALLOWEEN_BANNER_END_MS = Date.UTC(2026, 9, 31, 23, 59, 59, 999)

/**
 * Hanukkah 2026: first candle at sundown 4 Dec through the last day
 * (inclusive, UTC). Header sevivonim, sidebar hanukkiah, and terminal tape.
 * The hanukkiah lights one more branch each night after local sundown.
 */
export const HANUKKAH_BANNER_START_MS = Date.UTC(2026, 11, 4, 0, 0, 0, 0)
export const HANUKKAH_BANNER_END_MS = Date.UTC(2026, 11, 12, 23, 59, 59, 999)

/**
 * Christmas console decorations (header lights, sidebar scene, terminal tape).
 * Seven days ending on Christmas (inclusive, UTC).
 */
export const CHRISTMAS_BANNER_START_MS = Date.UTC(2026, 11, 19, 0, 0, 0, 0)
export const CHRISTMAS_BANNER_END_MS = Date.UTC(2026, 11, 25, 23, 59, 59, 999)

/**
 * Fourth of July console decorations (header bunting, sidebar fireworks,
 * terminal tape). Seven days ending on Independence Day 2027 (inclusive, UTC).
 */
export const FOURTH_OF_JULY_BANNER_START_MS = Date.UTC(2027, 5, 28, 0, 0, 0, 0)
export const FOURTH_OF_JULY_BANNER_END_MS = Date.UTC(
  2027,
  6,
  4,
  23,
  59,
  59,
  999,
)

/** Appwrite Rewind 2026: stays until someone dismisses it, or until Rewind closes. */
export const REWIND_PROMO_BANNER_START_MS = Date.UTC(2026, 11, 24, 0, 0, 0, 0)
export const REWIND_PROMO_BANNER_END_MS = REWIND_END_MS

/** Registered console promo banners (header strips, floating cards, takeovers). */
export const CONSOLE_BANNERS: readonly ConsoleBannerDefinition[] = [
  {
    id: REWIND_PROMO_BANNER_ID,
    title: 'Appwrite Rewind 2026',
    scope: 'console',
    placement: 'header',
    startMs: REWIND_PROMO_BANNER_START_MS,
    endMs: REWIND_PROMO_BANNER_END_MS,
    cloudOnly: true,
  },
  {
    id: INIT_RECAP_PROMO_BANNER_ID,
    title: 'Catch up on Init',
    scope: 'console',
    placement: 'bottom-left',
    startMs: INIT_RECAP_PROMO_BANNER_START_MS,
    endMs: INIT_RECAP_PROMO_BANNER_END_MS,
    cloudOnly: true,
    event: 'init-recap-promo-banner-view-recap',
  },
  {
    id: PRODUCT_HUNT_BANNER_ID,
    title: 'Appwrite 2.0 is launching on Product Hunt today',
    scope: 'console',
    placement: 'header',
    startMs: PRODUCT_HUNT_BANNER_START_MS,
    endMs: PRODUCT_HUNT_BANNER_END_MS,
    cloudOnly: true,
    event: 'product-hunt-banner-upvote',
  },
  {
    id: POSTGRES_PROMO_BANNER_ID,
    title: 'Appwrite now speaks PostgreSQL',
    scope: 'project',
    placement: 'header',
    startMs: POSTGRES_PROMO_BANNER_START_MS,
    endMs: POSTGRES_PROMO_BANNER_END_MS,
    cloudOnly: true,
    event: 'postgres-promo-banner-try-now',
  },
  {
    id: START_PROMO_BANNER_ID,
    title: 'Appwrite Start regional promo',
    scope: 'console',
    placement: 'header',
    startMs: START_PROMO_BANNER_START_MS,
    endMs: START_PROMO_BANNER_END_MS,
    cloudOnly: true,
    countries: START_PROMO_BANNER_COUNTRIES,
    event: 'start-promo-banner-learn-more',
  },
  {
    id: START_EXPANSION_PROMO_BANNER_ID,
    title: 'Appwrite Start in 15 more countries',
    scope: 'console',
    placement: 'header',
    startMs: START_EXPANSION_PROMO_BANNER_START_MS,
    endMs: START_EXPANSION_PROMO_BANNER_END_MS,
    cloudOnly: true,
    event: 'start-promo-banner-learn-more',
  },
  {
    id: START_DECEMBER_PROMO_BANNER_ID,
    title: 'Appwrite Start in 17 more countries',
    scope: 'console',
    placement: 'header',
    startMs: START_DECEMBER_PROMO_BANNER_START_MS,
    endMs: START_DECEMBER_PROMO_BANNER_END_MS,
    cloudOnly: true,
    event: 'start-promo-banner-learn-more',
  },
  {
    id: NATIVE_OAUTH_PROMO_BANNER_ID,
    title: 'Add native OAuth to your app',
    scope: 'project',
    placement: 'bottom-left',
    startMs: NATIVE_OAUTH_PROMO_BANNER_START_MS,
    endMs: NATIVE_OAUTH_PROMO_BANNER_END_MS,
    cloudOnly: true,
    event: 'native-oauth-promo-banner-open-settings',
  },
  {
    id: FIREWALL_PROMO_BANNER_ID,
    title: 'Appwrite Firewall',
    scope: 'console',
    placement: 'fullscreen',
    startMs: FIREWALL_PROMO_BANNER_START_MS,
    endMs: FIREWALL_PROMO_BANNER_END_MS,
    cloudOnly: true,
    event: 'firewall-promo-banner-learn-more',
  },
  {
    id: FIREWALL_SPIDER_PROMO_BANNER_ID,
    title: 'Firewall spider',
    scope: 'project',
    placement: 'overlay',
    startMs: FIREWALL_SPIDER_PROMO_BANNER_START_MS,
    endMs: FIREWALL_SPIDER_PROMO_BANNER_END_MS,
    cloudOnly: true,
    event: 'firewall-spider-promo-block',
  },
  {
    id: GITHUB_STAR_WIZARD_BANNER_ID,
    title: 'Star Appwrite on GitHub',
    scope: 'console',
    placement: 'fullscreen',
    startMs: GITHUB_STAR_WIZARD_START_MS,
    endMs: GITHUB_STAR_WIZARD_END_MS,
    event: 'github-star-wizard-star',
  },
  {
    id: MCP1_LAUNCH_BANNER_ID,
    title: 'MCP1 by Appwrite: one URL for every MCP server',
    scope: 'console',
    placement: 'header',
    startMs: MCP1_LAUNCH_BANNER_START_MS,
    endMs: MCP1_LAUNCH_BANNER_END_MS,
    cloudOnly: true,
    event: 'mcp1-launch-banner-try',
  },
  {
    id: TERRAFORM_PROMO_BANNER_ID,
    title: 'Manage Appwrite with Terraform',
    scope: 'project',
    placement: 'popover',
    startMs: TERRAFORM_PROMO_BANNER_START_MS,
    endMs: TERRAFORM_PROMO_BANNER_END_MS,
    cloudOnly: true,
    event: 'terraform-promo-set-up',
  },
  {
    id: BEEP_HEADER_PROMO_BANNER_ID,
    title: 'Appwrite Beep in the header',
    scope: 'console',
    placement: 'header',
    startMs: BEEP_HEADER_PROMO_BANNER_START_MS,
    endMs: BEEP_HEADER_PROMO_BANNER_END_MS,
    cloudOnly: true,
    event: 'beep-header-promo-phone',
  },
  {
    id: ROADMAP_FEEDBACK_BANNER_ID,
    title: '2027 roadmap feedback',
    scope: 'console',
    placement: 'header',
    startMs: ROADMAP_FEEDBACK_BANNER_START_MS,
    endMs: ROADMAP_FEEDBACK_BANNER_END_MS,
    cloudOnly: true,
    event: 'roadmap-feedback-banner-open',
  },
  {
    id: HALLOWEEN_BANNER_ID,
    title: 'Halloween',
    scope: 'console',
    placement: 'overlay',
    startMs: HALLOWEEN_BANNER_START_MS,
    endMs: HALLOWEEN_BANNER_END_MS,
    cloudOnly: true,
    countries: HALLOWEEN_BANNER_COUNTRIES,
  },
  {
    id: HANUKKAH_BANNER_ID,
    title: 'Hanukkah',
    scope: 'console',
    placement: 'overlay',
    startMs: HANUKKAH_BANNER_START_MS,
    endMs: HANUKKAH_BANNER_END_MS,
    cloudOnly: true,
    countries: HANUKKAH_BANNER_COUNTRIES,
  },
  {
    id: CHRISTMAS_BANNER_ID,
    title: 'Christmas',
    scope: 'console',
    placement: 'overlay',
    startMs: CHRISTMAS_BANNER_START_MS,
    endMs: CHRISTMAS_BANNER_END_MS,
    cloudOnly: true,
  },
  {
    id: FOURTH_OF_JULY_BANNER_ID,
    title: 'Fourth of July',
    scope: 'console',
    placement: 'overlay',
    startMs: FOURTH_OF_JULY_BANNER_START_MS,
    endMs: FOURTH_OF_JULY_BANNER_END_MS,
    cloudOnly: true,
    countries: FOURTH_OF_JULY_BANNER_COUNTRIES,
  },
] as const

export function getConsoleBannerById(
  id: string,
): ConsoleBannerDefinition | undefined {
  return CONSOLE_BANNERS.find((banner) => banner.id === id)
}

export type ConsoleBannerScheduleStatus = 'upcoming' | 'active' | 'expired'

export function getConsoleBannerScheduleStatus(
  banner: ConsoleBannerDefinition,
  now: Date = new Date(),
): ConsoleBannerScheduleStatus {
  const ms = now.getTime()
  if (ms < banner.startMs) return 'upcoming'
  if (ms > banner.endMs) return 'expired'
  return 'active'
}

export function isConsoleBannerScheduled(
  banner: ConsoleBannerDefinition,
  now: Date = new Date(),
): boolean {
  return getConsoleBannerScheduleStatus(banner, now) === 'active'
}

export function formatConsoleBannerUtcRange(
  banner: ConsoleBannerDefinition,
): string {
  const fmt = new Intl.DateTimeFormat('en-US', {
    timeZone: 'UTC',
    month: 'short',
    day: 'numeric',
    year: 'numeric',
  })
  return `${fmt.format(new Date(banner.startMs))} – ${fmt.format(new Date(banner.endMs))} UTC`
}

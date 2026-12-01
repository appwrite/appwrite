import type { LucideIcon } from 'lucide-react'
import type { InitEventTicketConfig } from '@/lib/init/ticket-types'
import type { ProductIcon } from '@/lib/products/types'

export type LaunchEventStatus = 'upcoming' | 'active' | 'past'

export type LaunchActivityStatus = 'live' | 'upcoming' | 'scheduled'

export type LaunchSchedulePlatform = 'youtube' | 'discord' | 'reddit'

export interface LaunchEventDayResource {
  id: string
  typeLabel: string
  title: string
  href: string
  actionLabel: string
}

export interface LaunchEventDayVideo {
  id: string
  label: string
  href?: string
}

export type InitDayMockVisualId =
  | 'appwrite-2'
  | 'postgres'
  | 'databases'
  | 's3-storage'
  | 'firewall'
  | 'analytics'
  | 'videos'
  | 'zero'
  | 'monitors-beep'
  | 'monitors'
  | 'beep'
  | 'reviews'
  | 'tablesdb'

export interface LaunchEventDayVisual {
  mockVisualId: InitDayMockVisualId
  /** Accessible label for the mock UI frame. */
  imageAlt: string
}

/** A launch film played with the Appwrite player when a day's cover is clicked. */
export interface LaunchEventDayFilm {
  /** The Appwrite project the video lives in (public read). */
  projectId: string
  /** The project's region (`fra`), for the regional host and its CDN. */
  region?: string
  videoId: string
  /** Switcher label when a day has several films (Monitors, Beep). */
  label: string
}

/**
 * One launch on a day that has several (Monitors and Beep): its own title,
 * copy, cover, film and links, drawn as its own section of the day's card.
 */
export interface LaunchEventDayAnnouncement {
  id: string
  title: string
  longDescription: string
  visual?: LaunchEventDayVisual
  films?: LaunchEventDayFilm[]
  resources: LaunchEventDayResource[]
}

export interface LaunchEventDay {
  day: number
  dateLabel: string
  weekdayLabel: string
  title: string
  description: string
  longDescription: string
  /** The product's own icon where it has one (Zero's slashed zero), else Lucide. */
  icon: ProductIcon
  visual?: LaunchEventDayVisual
  /** Launch films for the day, in order; the cover plays the first. */
  films?: LaunchEventDayFilm[]
  /**
   * A day with several launches lists each; the card draws one section per
   * announcement, and the day's own title, copy and films stand for them all
   * elsewhere (day nav, hero, presence).
   */
  announcements?: LaunchEventDayAnnouncement[]
  /**
   * This day launches the player the films play in: once it is revealed, the
   * films say they are powered by Appwrite Videos.
   */
  launchesFilmPlayer?: boolean
  isLive?: boolean
  sessionCount: number
  resources: LaunchEventDayResource[]
  footerVideos?: LaunchEventDayVideo[]
  /** Header CTA beside the logo while this day is active during the event. */
  headerNavCta?: LaunchEventCta
  /** Names the day in place of "Day N" (Init 5's "One more thing"). */
  label?: string
  /**
   * A surprise day comes after the launch week: it stays off the page until
   * the day before it, shows as a locked card that day, and unlocks on its
   * own day. The week's last launch day, finale and AMA do not move for it.
   */
  surprise?: boolean
}

/** Public placeholder for a launch day that has not unlocked yet (no sensitive content). */
export interface LaunchEventDayLocked {
  day: number
  dateLabel: string
  weekdayLabel: string
  label?: string
  surprise?: boolean
  isLocked: true
}

/** "Day 3", or the day's own name ("One more thing"). */
export function formatLaunchEventDayName(day: {
  day: number
  label?: string
}): string {
  return day.label ?? `Day ${day.day}`
}

/** The launch week's last day; a surprise day after it does not count. */
export function getLaunchWeekLastDay(
  days: ReadonlyArray<{ day: number; surprise?: boolean }>,
): number {
  return days.reduce(
    (max, day) => (day.surprise ? max : Math.max(max, day.day)),
    0,
  )
}

export type LaunchEventDayView = LaunchEventDay | LaunchEventDayLocked

/** Every launch film of a day: its own, or each announcement's in order. */
export function getLaunchEventDayFilms(
  day: LaunchEventDay,
): LaunchEventDayFilm[] {
  return day.announcements?.length
    ? day.announcements.flatMap((announcement) => announcement.films ?? [])
    : (day.films ?? [])
}

/** True once the day that launches the films' player has been revealed. */
export function isFilmPlayerRevealed(event: InitDisplayEvent): boolean {
  return event.days.some(
    (day) => !isLaunchEventDayLocked(day) && day.launchesFilmPlayer === true,
  )
}

export function isLaunchEventDayLocked(
  day: LaunchEventDayView,
): day is LaunchEventDayLocked {
  return 'isLocked' in day && day.isLocked === true
}

/** Launch event prepared for display with day-based visibility applied. */
export type InitDisplayEvent = LaunchEvent & {
  currentDay: number
  days: LaunchEventDayView[]
  /** True after the launch week ends - all days unlocked, no live state. */
  isRecapMode: boolean
}

export interface LaunchEventScheduleItem {
  id: string
  day: number
  title: string
  platform: LaunchSchedulePlatform
  /** Absolute session start, authored in IST (e.g. `2026-08-31T21:30:00+05:30`). */
  startsAt: string
  href?: string
  /**
   * Authored: this session is a livestream that can show "Live now" after start.
   * Display: set true only while the session is live (for one hour after
   * `startsAt` on the current day).
   */
  isLive?: boolean
  /** Display-only: within 1 hour before `startsAt` on the current unlocked day. */
  isStartingSoon?: boolean
}

export interface LaunchEventActivity {
  id: string
  title: string
  statusLabel: string
  status: LaunchActivityStatus
}

export interface LaunchEventOnlineUser {
  id: string
  /** Console account ID (`presence.userId`); use for self-matching when `id` is anonymized. */
  ownerId?: string
  name: string
  activity: string
  isLive?: boolean
  theme?: 'light' | 'dark'
  /** ISO 3166-1 alpha-2 country code from locale API. */
  countryCode?: string
  /** SHA-256 hex of lowercase trimmed email for `avatars.getPhoto`. */
  emailHash?: string
  /** When this user became online for the current Init session (ISO 8601). */
  onlineAt?: string
  /** Presence row uses an anonymous ID; name, photo, and country are withheld. */
  identityHidden?: boolean
}

export interface InitCommunityCountry {
  code: string
  count: number
}

export type LaunchEventUserPresence = 'online' | 'recent'

export interface LaunchEventInvolvement {
  id: string
  title: string
  description: string
  icon?: LucideIcon
  /** Brand icon path (e.g. Discord) - rendered instead of `icon` when set. */
  iconSrc?: string
  href?: string
}

export interface LaunchEventCta {
  label: string
  href?: string
  /** Internal TanStack Router path (e.g. `/sign-up`). */
  to?: string
  /** Redirect search param for auth routes (e.g. `/init`). */
  redirect?: string
  external?: boolean
}

/** Ghost nav button beside the logo on `/init` (before vs during/after the event). */
export interface LaunchEventHeaderNavCta {
  label: string
  /** Internal TanStack Router path (e.g. `/`). */
  to?: string
  /** External URL when `to` is not set. */
  href?: string
  external?: boolean
}

export interface LaunchEventHeaderNavCtaConfig {
  beforeEvent?: Partial<LaunchEventHeaderNavCta>
  duringAfterEvent?: Partial<LaunchEventHeaderNavCta>
}

export interface LaunchEventLiveBanner {
  title: string
  href?: string
  /** The banner's button; defaults to "Watch" (a stream). */
  actionLabel?: string
  /**
   * Set by visibility: `startingSoon` within 1h of the livestream start,
   * `live` after it begins. Omitted on authored event data.
   */
  mode?: 'startingSoon' | 'live'
}

export interface LaunchEventGiveaway {
  title: string
  description: string
  imageAlt: string
  imageSrcLight: string
  imageSrcDark: string
  ctaLabel?: string
  ctaHref?: string
  secondaryCtaLabel?: string
  secondaryCtaHref?: string
}

export interface LaunchEventPrizeVisual {
  imageAlt: string
  imageSrcLight?: string
  imageSrcDark?: string
}

/** One Init session per day that includes an Appwrite swag giveaway. */
export interface LaunchEventDailyPrize {
  day: number
  dateLabel: string
  scheduleItemId: string
  sessionTitle: string
  platform: LaunchSchedulePlatform
  href?: string
  prizeDescription: string
  /** What someone looking at this prize shows as in the online list. */
  presenceActivity?: string
  visual?: LaunchEventPrizeVisual
}

export interface LaunchEventGrandPrize {
  day: number
  dateLabel: string
  title: string
  description: string
  eligibility: string
  scheduleItemId?: string
  sessionTitle?: string
  platform?: LaunchSchedulePlatform
  href?: string
  /** What someone looking at the grand prize shows as in the online list. */
  presenceActivity?: string
  visual?: LaunchEventPrizeVisual
}

export interface LaunchEventPrizes {
  sectionTitle?: string
  sectionDescription?: string
  dailyHeading?: string
  dailyPrizeLabel?: string
  grandPrizeHeading?: string
  dailyGiveaways: LaunchEventDailyPrize[]
  grandPrize: LaunchEventGrandPrize
}

export interface LaunchEventRecapTicketCopy {
  titleAuthenticated: string
  titleGuest: string
  descriptionAuthenticated: string
  descriptionGuest: string
  descriptionCollapsedAuthenticated: string
  descriptionCollapsedGuest: string
  shareButtonLabel?: string
}

export interface LaunchEventReleaseOption {
  title: string
  description: string
  ctaLabel: string
  href: string
  external?: boolean
  /**
   * Init day when this option becomes available.
   * Defaults to the section `unlockDay` when omitted.
   */
  unlockDay?: number
  /** Compact availability line (e.g. "Live each Init day"). */
  availabilityLabel?: string
}

/** Stage contrasting Cloud (day-by-day) and self-host (full release) availability. */
export interface LaunchEventReleaseAvailability {
  /**
   * Init day when the full release path (typically self-host) unlocks.
   * Cloud may unlock earlier via its own `unlockDay`.
   */
  unlockDay: number
  sectionTitle: string
  sectionDescription?: string
  /** Title while the full-release path is still locked. */
  lockedTitle: string
  lockedDescription: string
  cloud: LaunchEventReleaseOption
  selfHosted: LaunchEventReleaseOption
}

export interface LaunchEventRecap {
  /** Hero headline when the event week has ended. */
  headline: string
  /** Hero description in recap mode. */
  description: string
  /** Top banner message below the header. */
  bannerMessage?: string
  /** Section above the day timeline in recap mode. */
  introTitle?: string
  introDescription?: string
  /** Replaces "Ways to get involved" in recap mode. */
  getInvolvedSectionTitle?: string
  /** Cards shown instead of live-event getInvolved links. */
  getInvolved?: LaunchEventInvolvement[]
  /** Ticket section copy overrides. */
  ticket?: LaunchEventRecapTicketCopy
}

/** Site-wide promo banner copy for each phase of the event. */
export interface LaunchEventPromoBanner {
  before: string
  /** Shown while live when today's launch has no title to lead with. */
  during: string
  after: string
}

export interface LaunchEvent {
  id: string
  slug: string
  name: string
  dateRangeLabel: string
  headline: string
  description: string
  startDate: string
  endDate: string
  status: LaunchEventStatus
  /** When set, this event is shown on `/init` regardless of date ordering. */
  featured?: boolean
  /** When true, online sidebar and hero counts use the console Presences API. */
  presenceEnabled?: boolean
  /** Ticket type rules and matchers for this event's pass artwork. */
  tickets: InitEventTicketConfig
  days: LaunchEventDay[]
  schedule: LaunchEventScheduleItem[]
  liveActivities: LaunchEventActivity[]
  onlineUsers: LaunchEventOnlineUser[]
  recentlyOnlineUsers: LaunchEventOnlineUser[]
  onlineCount: number
  hiddenOnlineCount: number
  onlineCountCapped: boolean
  othersOnlineCount: number
  liveBanner?: LaunchEventLiveBanner
  primaryCta: LaunchEventCta
  secondaryCta?: LaunchEventCta
  /** Header back/exit CTA beside the logo on `/init`. */
  headerNavCta?: LaunchEventHeaderNavCtaConfig
  giveaway?: LaunchEventGiveaway
  /** Daily swag sessions and grand prize details for the bottom prizes section. */
  prizes?: LaunchEventPrizes
  /** Copy and labels shown after the launch week ends. */
  recap?: LaunchEventRecap
  /** Site-wide promo banner copy; falls back to the generic Init copy. */
  promoBanner?: LaunchEventPromoBanner
  /** Availability cards shown after the final Init day. */
  releaseAvailability?: LaunchEventReleaseAvailability
  getInvolved: LaunchEventInvolvement[]
}

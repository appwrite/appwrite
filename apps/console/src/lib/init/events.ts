import { Gift, Rocket, Ticket } from 'lucide-react'
import { loadDebugOverrides } from '@/lib/debug-overrides'
import { INIT_JULY_2026_DAYS, INIT_JULY_2026_SCHEDULE } from './day-details'
import {
  INIT_NOV_2026_DAYS,
  INIT_NOV_2026_PRIZES,
  INIT_NOV_2026_SCHEDULE,
} from './init-nov-2026-content'
import {
  INIT_JULY_2026_TICKET_CONFIG,
  INIT_NOV_2026_TICKET_CONFIG,
} from './ticket-config'
import { INIT_JULY_2026_PRIZES } from './prizes'
import { isKnownLaunchEventId } from './init-event-catalog'
import { INIT_YOUTUBE_CHANNEL_HREF } from './links'
import { parseDateOnly } from './dates'
import { resolveInitCurrentDay } from './event-visibility'
import {
  getInitMockCurrentDayDefault,
  getInitMockDayAfter,
  INIT_MOCK_DAY_BEFORE,
} from './mock-current-day'
import {
  INIT_PRIZES_SECTION_ID,
  INIT_TICKET_SECTION_ID,
} from './init-section-ids'
import type {
  LaunchEvent,
  LaunchEventStatus,
  LaunchEventHeaderNavCta,
} from './types'

/** Add new launch-week events here; the page resolves the active one automatically. */
export const LAUNCH_EVENTS: LaunchEvent[] = [
  {
    id: 'init-july-2026',
    slug: 'init-july-2026',
    name: 'init',
    dateRangeLabel: 'AUGUST 31 - SEPTEMBER 4',
    headline: 'Init is happening August 31 - September 4',
    description:
      'Appwrite Init is happening August 31 - September 4. A week of exciting product launches, live sessions, and community events. Five days of launches, demos, and surprises.',
    startDate: '2026-08-31',
    endDate: '2026-09-04',
    status: 'active',
    presenceEnabled: true,
    tickets: INIT_JULY_2026_TICKET_CONFIG,
    primaryCta: {
      label: 'Claim your ticket',
      to: '/sign-up',
      redirect: '/init',
    },
    headerNavCta: {
      beforeEvent: {
        label: 'Back to Appwrite',
        href: '/home',
        external: false,
      },
      duringAfterEvent: {
        label: 'Explore Appwrite',
        href: '/home',
        external: false,
      },
    },
    liveBanner: {
      title: 'Appwrite 2.0 launch',
      href: INIT_YOUTUBE_CHANNEL_HREF,
    },
    onlineCount: 0,
    hiddenOnlineCount: 0,
    onlineCountCapped: false,
    othersOnlineCount: 0,
    days: INIT_JULY_2026_DAYS,
    schedule: INIT_JULY_2026_SCHEDULE,
    onlineUsers: [],
    recentlyOnlineUsers: [],
    liveActivities: [
      {
        id: 'appwrite-2',
        title: 'Appwrite 2.0 launch',
        statusLabel: 'Live now',
        status: 'live',
      },
      {
        id: 'databases',
        title: 'PostgreSQL comes to Appwrite',
        statusLabel: 'Starting in 15m',
        status: 'upcoming',
      },
      {
        id: 'servers',
        title: 'VectorsDB, DocumentsDB & MySQL',
        statusLabel: 'Starting in 1h',
        status: 'scheduled',
      },
    ],
    giveaway: {
      title: 'Init giveaways',
      description:
        'Win an Appwrite hoodie and tee, light and dark Appwriter keyboards, a RUNTIME bottle, and more on days 1-4. Day 5 grand prize: 12 months of Claude Max 20x.',
      ctaLabel: 'View all prizes',
      ctaHref: `#${INIT_PRIZES_SECTION_ID}`,
      secondaryCtaLabel: 'Join on Discord',
      secondaryCtaHref: '/discord',
      imageSrcLight: '/images/init/giveaway-swag-promo-light.jpg',
      imageSrcDark: '/images/init/giveaway-swag-promo.jpg',
      imageAlt:
        'Appwrite swag including a hoodie, cap, water bottle, tee, Appwriter keyboards, and a Claude Max 12-month subscription card',
    },
    prizes: INIT_JULY_2026_PRIZES,
    releaseAvailability: {
      unlockDay: 5,
      sectionTitle: 'Cloud and Self-host are live.',
      sectionDescription:
        'Every Init feature is available on Appwrite Cloud, and Community Edition ships the complete Appwrite 2.0 release for self-hosting.',
      lockedTitle: 'Cloud ships daily. Self-host unlocks soon.',
      lockedDescription:
        'Every Init feature goes live on Appwrite Cloud the same day. Community Edition unlocks with the complete release when Init week wraps up.',
      cloud: {
        title: 'Appwrite Cloud',
        availabilityLabel: 'Live each Init day',
        unlockDay: 1,
        description: "Each day's feature goes live on Cloud the day it drops.",
        ctaLabel: 'Get started',
        href: '/',
      },
      selfHosted: {
        title: 'Community Edition',
        availabilityLabel: 'Complete release',
        description:
          'Self-host the full Appwrite 2.0 package on your infrastructure.',
        ctaLabel: 'Installation docs',
        href: '/docs/advanced/self-hosting',
      },
    },
    getInvolved: [
      {
        id: 'ticket',
        title: 'Claim your ticket',
        description: 'Get access and unlock exclusive swag.',
        icon: Ticket,
        href: `#${INIT_TICKET_SECTION_ID}`,
      },
      {
        id: 'community',
        title: 'Join the conversation',
        description: 'Share feedback and connect with the community.',
        iconSrc: '/icons/discord-simple.svg',
        href: '/discord',
      },
      {
        id: 'swag',
        title: 'Earn launch rewards',
        description:
          'Join daily sessions and enter the day 5 grand prize draw.',
        icon: Gift,
        href: `#${INIT_PRIZES_SECTION_ID}`,
      },
    ],
    recap: {
      headline: 'Init recap',
      description:
        'Five days of launches are in the books. Rewatch sessions, explore every announcement, and catch up on what you missed from Init August 31 - September 4.',
      bannerMessage:
        'Init August 31 - September 4 has ended. Browse the full recap below.',
      introTitle: 'Everything we shipped',
      introDescription:
        'From Appwrite 2.0 to Firewall, OAuth, and Domains. Explore the full launch timeline, blog posts, and session replays.',
      getInvolvedSectionTitle: 'Keep exploring',
      getInvolved: [
        {
          id: 'explore',
          title: 'Explore Appwrite',
          description: 'Try the launches from Init week in your project today.',
          icon: Rocket,
          href: '/home',
        },
        {
          id: 'community',
          title: 'Join the conversation',
          description:
            'Share feedback and stay connected with the Appwrite community.',
          iconSrc: '/icons/discord-simple.svg',
          href: '/discord',
        },
      ],
      ticket: {
        titleAuthenticated: 'Your Init ticket',
        titleGuest: 'View your Init ticket',
        descriptionAuthenticated:
          'Your personalized pass from Init week. Customize it, export a share video, or post it on socials.',
        descriptionGuest:
          'Sign in to view your personalized Init pass and share your experience from launch week.',
        descriptionCollapsedAuthenticated:
          'Customize and share your Init pass.',
        descriptionCollapsedGuest: 'Sign in to view your Init pass.',
        shareButtonLabel: 'Share ticket',
      },
    },
  },
  {
    id: 'init-nov-2026',
    slug: 'init-nov-2026',
    name: 'init',
    dateRangeLabel: 'NOVEMBER 30 - DECEMBER 4',
    headline: 'Init returns November 30 - December 4',
    description:
      'Init is back, and this one is electric: five days, a new reveal every day, live Discord events, and giveaways. November 30 - December 4.',
    startDate: '2026-11-30',
    endDate: '2026-12-04',
    // 'active' lets the status follow the dates: upcoming, then live, then past.
    status: 'active',
    featured: true,
    presenceEnabled: true,
    tickets: INIT_NOV_2026_TICKET_CONFIG,
    primaryCta: {
      label: 'Claim your ticket',
      to: '/sign-up',
      redirect: '/init',
    },
    headerNavCta: {
      beforeEvent: {
        label: 'Back to Appwrite',
        href: '/home',
        external: false,
      },
      duringAfterEvent: {
        label: 'Explore Appwrite',
        href: '/home',
        external: false,
      },
    },
    liveBanner: {
      title: 'Init 5 launch event',
      href: '/discord',
      actionLabel: 'Join event',
    },
    onlineCount: 0,
    hiddenOnlineCount: 0,
    onlineCountCapped: false,
    othersOnlineCount: 0,
    days: INIT_NOV_2026_DAYS,
    schedule: INIT_NOV_2026_SCHEDULE,
    onlineUsers: [],
    recentlyOnlineUsers: [],
    liveActivities: [],
    giveaway: {
      title: 'Init giveaways',
      description:
        'Daily swag on days 1-4, and the full Init 5 swag collection as the day 5 grand prize.',
      ctaLabel: 'View all prizes',
      ctaHref: `#${INIT_PRIZES_SECTION_ID}`,
      secondaryCtaLabel: 'Join on Discord',
      secondaryCtaHref: '/discord',
      // Init has no light theme: both themes show the image on its own dark ground.
      imageSrcLight: '/images/init/giveaway-swag-promo-init-5.jpg',
      imageSrcDark: '/images/init/giveaway-swag-promo-init-5.jpg',
      imageAlt:
        'Init 5 swag including a hoodie, tee, cap, beanie and mug, in front of the Init 5 mark',
    },
    prizes: INIT_NOV_2026_PRIZES,
    releaseAvailability: {
      unlockDay: 5,
      sectionTitle: 'Cloud and Self-host are live.',
      sectionDescription:
        'Every Init 5 feature is live on Appwrite Cloud, and Community Edition ships them all for self-hosting.',
      lockedTitle: 'Cloud ships daily. Self-host lands when Init wraps.',
      lockedDescription:
        'Each Init 5 feature goes live on Appwrite Cloud on its launch day. Community Edition ships every feature for self-hosting at the end of Init week.',
      cloud: {
        title: 'Appwrite Cloud',
        availabilityLabel: 'Live each Init day',
        unlockDay: 1,
        description: "Each day's feature goes live on Cloud the day it drops.",
        ctaLabel: 'Get started',
        href: '/',
      },
      selfHosted: {
        title: 'Community Edition',
        availabilityLabel: 'End of Init week',
        description:
          'Self-host every Init 5 feature on your own infrastructure.',
        ctaLabel: 'Installation docs',
        href: '/docs/advanced/self-hosting',
      },
    },
    getInvolved: [
      {
        id: 'ticket',
        title: 'Claim your ticket',
        description: 'Get access and unlock exclusive swag.',
        icon: Ticket,
        href: `#${INIT_TICKET_SECTION_ID}`,
      },
      {
        id: 'community',
        title: 'Join the conversation',
        description: 'Share feedback and connect with the community.',
        iconSrc: '/icons/discord-simple.svg',
        href: '/discord',
      },
      {
        id: 'swag',
        title: 'Earn launch rewards',
        description:
          'Join daily sessions and enter the day 5 grand prize draw.',
        icon: Gift,
        href: `#${INIT_PRIZES_SECTION_ID}`,
      },
    ],
    promoBanner: {
      before:
        'Join us on our biggest Init ever. 5 days, 5 new product launches. It will be electric.',
      during:
        "Init 5 is live. Catch today's reveal and join the launch event on Discord.",
      after: 'Init 5 is a wrap. Explore every launch from the week.',
    },
    recap: {
      headline: 'Init recap',
      description:
        'Five days of Init 5 launches are in the books. Explore every announcement from November 30 - December 4.',
      bannerMessage:
        'Init November 30 - December 4 has ended. Browse the full recap below.',
      introTitle: 'Everything we shipped',
      introDescription:
        'From Appwrite Analytics and Videos to Appwrite Zero, Monitors, Beep, Reviews, and what is next for TablesDB. Explore the full launch timeline.',
      getInvolvedSectionTitle: 'Keep exploring',
      getInvolved: [
        {
          id: 'explore',
          title: 'Explore Appwrite',
          description: 'Try the Init 5 launches in your project today.',
          icon: Rocket,
          href: '/home',
        },
        {
          id: 'community',
          title: 'Join the conversation',
          description:
            'Share feedback and stay connected with the Appwrite community.',
          iconSrc: '/icons/discord-simple.svg',
          href: '/discord',
        },
      ],
      ticket: {
        titleAuthenticated: 'Your Init ticket',
        titleGuest: 'View your Init ticket',
        descriptionAuthenticated:
          'Your personalized pass from Init week. Customize it, export a share video, or post it on socials.',
        descriptionGuest:
          'Sign in to view your personalized Init pass and share your experience from launch week.',
        descriptionCollapsedAuthenticated:
          'Customize and share your Init pass.',
        descriptionCollapsedGuest: 'Sign in to view your Init pass.',
        shareButtonLabel: 'Share ticket',
      },
    },
  },
]

export function getLaunchEventDerivedStatus(
  event: LaunchEvent,
  now = new Date(),
): LaunchEventStatus {
  if (event.status !== 'upcoming' && event.status !== 'past') {
    const start = parseDateOnly(event.startDate)
    const end = parseDateOnly(event.endDate)
    end.setHours(23, 59, 59, 999)

    if (now < start) return 'upcoming'
    if (now > end) return 'past'
    return 'active'
  }
  return event.status
}

function stripTrailingSlashes(path: string): string {
  let normalized = path
  while (normalized.length > 1 && normalized.endsWith('/')) {
    normalized = normalized.slice(0, -1)
  }
  return normalized || '/'
}

/** `/init?event=` while the Init page is open. Other routes keep production resolution. */
function readInitPageBrowseEventSlug(): string | undefined {
  if (typeof window === 'undefined') return undefined
  if (stripTrailingSlashes(window.location.pathname) !== '/init')
    return undefined
  const value = new URLSearchParams(window.location.search).get('event')?.trim()
  return value ? value : undefined
}

function resolveDebugActiveLaunchEvent(
  now: Date,
  activeEventId: string | null | undefined,
): LaunchEvent | undefined {
  const id =
    activeEventId !== undefined
      ? activeEventId
      : typeof window === 'undefined'
        ? null
        : loadDebugOverrides().mockInitActiveEventId
  if (!id || !isKnownLaunchEventId(id)) return undefined
  const event = LAUNCH_EVENTS.find((entry) => entry.id === id)
  if (!event) return undefined
  return { ...event, status: getLaunchEventDerivedStatus(event, now) }
}

export type GetActiveLaunchEventOptions = {
  /** `/init?event=` slug or id when browsing past or future Init weeks. */
  browseEventSlug?: string | null
  /**
   * Debug override for the active event. Pass `null` for the production
   * default. Omit to read the override from this browser's debug storage.
   */
  activeEventId?: string | null
}

/** Prefer a debug override, then a browse param, then the featured event. */
export function getActiveLaunchEvent(
  now = new Date(),
  options?: GetActiveLaunchEventOptions,
): LaunchEvent | undefined {
  const debugEvent = resolveDebugActiveLaunchEvent(now, options?.activeEventId)
  if (debugEvent) return debugEvent

  const browseParam = (
    options?.browseEventSlug ?? readInitPageBrowseEventSlug()
  )?.trim()
  const browsed = browseParam
    ? (LAUNCH_EVENTS.find((event) => event.slug === browseParam) ??
      LAUNCH_EVENTS.find((event) => event.id === browseParam))
    : undefined
  if (browsed) {
    return { ...browsed, status: getLaunchEventDerivedStatus(browsed, now) }
  }

  const featured = LAUNCH_EVENTS.find((event) => event.featured)
  if (featured) {
    return { ...featured, status: getLaunchEventDerivedStatus(featured, now) }
  }

  const withDerivedStatus = LAUNCH_EVENTS.map((event) => ({
    ...event,
    status: getLaunchEventDerivedStatus(event, now),
  }))

  const active = withDerivedStatus.find((event) => event.status === 'active')
  if (active) return active

  const upcoming = withDerivedStatus
    .filter((event) => event.status === 'upcoming')
    .sort(
      (a, b) =>
        parseDateOnly(a.startDate).getTime() -
        parseDateOnly(b.startDate).getTime(),
    )
  if (upcoming[0]) return upcoming[0]

  const past = withDerivedStatus
    .filter((event) => event.status === 'past')
    .sort(
      (a, b) =>
        parseDateOnly(b.endDate).getTime() - parseDateOnly(a.endDate).getTime(),
    )
  return past[0]
}

export function getLaunchEventBySlug(slug: string): LaunchEvent | undefined {
  return LAUNCH_EVENTS.find((event) => event.slug === slug)
}

const DEFAULT_INIT_HEADER_NAV_BEFORE: LaunchEventHeaderNavCta = {
  label: 'Back to Appwrite',
  href: '/home',
  external: false,
}

const DEFAULT_INIT_HEADER_NAV_DURING_AFTER: LaunchEventHeaderNavCta = {
  label: 'Explore Appwrite',
  href: '/home',
  external: false,
}

function dayHeaderNavCtaToHeaderNav(
  dayCta: NonNullable<LaunchEvent['days'][number]['headerNavCta']>,
): LaunchEventHeaderNavCta {
  return {
    label: dayCta.label,
    href: dayCta.href,
    external: dayCta.external ?? true,
  }
}

/** Match controlled current day to header CTA phase. */
function resolveInitHeaderNavPhase(
  event: LaunchEvent | undefined,
  currentDay: number,
): LaunchEventStatus {
  if (!event) return 'upcoming'

  const maxDay = event.days.reduce((max, day) => Math.max(max, day.day), 0)
  const mockAfterDay = getInitMockDayAfter(maxDay)

  if (currentDay <= INIT_MOCK_DAY_BEFORE) return 'upcoming'
  if (currentDay >= mockAfterDay) return 'past'
  return 'active'
}

/** Header ghost button on `/init` - before event vs per-day during vs after. */
export function resolveInitHeaderNavCta(options?: {
  event?: LaunchEvent
  now?: Date
  currentDay?: number
}): LaunchEventHeaderNavCta {
  const now = options?.now ?? new Date()
  const activeEvent = options?.event ?? getActiveLaunchEvent(now)
  const overrides = activeEvent?.headerNavCta
  const currentDay = options?.currentDay ?? getInitMockCurrentDayDefault()
  const phase = resolveInitHeaderNavPhase(activeEvent, currentDay)

  if (phase === 'upcoming') {
    return { ...DEFAULT_INIT_HEADER_NAV_BEFORE, ...overrides?.beforeEvent }
  }

  if (phase === 'active' && activeEvent) {
    const resolvedDay = resolveInitCurrentDay(activeEvent, currentDay)
    const day = activeEvent.days.find((entry) => entry.day === resolvedDay)
    if (day?.headerNavCta) {
      return dayHeaderNavCtaToHeaderNav(day.headerNavCta)
    }
  }

  return {
    ...DEFAULT_INIT_HEADER_NAV_DURING_AFTER,
    ...overrides?.duringAfterEvent,
  }
}

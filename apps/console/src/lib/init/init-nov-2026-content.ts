import {
  BarChart3,
  BellRing,
  GitPullRequest,
  Table2,
  Video,
} from 'lucide-react'
import type {
  LaunchEventDay,
  LaunchEventPrizes,
  LaunchEventScheduleItem,
} from './types'
/** Init 5's launch events happen on the Appwrite Discord server, one event per day. */
const INIT_DISCORD_EVENT_HREFS = {
  1: 'https://discord.gg/bRP2nEsyx?event=1575942749016957008',
  2: 'https://discord.gg/bRP2nEsyx?event=1575942913379274772',
  3: 'https://discord.gg/bRP2nEsyx?event=1575943040512823467',
  4: 'https://discord.gg/bRP2nEsyx?event=1575943167709155448',
  5: 'https://discord.gg/bRP2nEsyx?event=1575943306456596550',
} as const
import { ZERO_PRODUCT_ICON } from '@/lib/zero/product-icon'

/**
 * The Init project, where the launch films live as public Appwrite Videos
 * (HLS at 360p, 720p and 1080p), uploaded from the videos repo's renders.
 */
const INIT_FILMS_PROJECT_ID = '659868b10fff07726b85'

function film(videoId: string, label: string) {
  return { projectId: INIT_FILMS_PROJECT_ID, videoId, label }
}

export const INIT_NOV_2026_DAYS: LaunchEventDay[] = [
  {
    day: 1,
    dateLabel: 'NOVEMBER 30',
    weekdayLabel: 'MONDAY, NOVEMBER 30',
    films: [film('6b0aab0d22ef06964aaa', 'Appwrite Analytics')],
    title: 'Introducing Appwrite Analytics',
    description: 'Privacy-friendly analytics for your websites and apps.',
    longDescription:
      'See who visits your websites and apps, track pageviews and custom events without cookies, and find out where visitors come from, right next to the rest of your project.',
    icon: BarChart3,
    visual: {
      mockVisualId: 'analytics',
      imageAlt:
        'Appwrite Analytics without cookies: visitors, pageviews and a week of traffic for example.com',
    },
    isLive: true,
    sessionCount: 1,
    headerNavCta: {
      label: 'Explore Appwrite Analytics',
      href: '/products/analytics',
      external: false,
    },
    resources: [
      {
        id: 'init5-day1-announce',
        typeLabel: 'Blog',
        title: 'Introducing Appwrite Analytics',
        href: '/blog/post/introducing-appwrite-analytics',
        actionLabel: 'Read article',
      },
      {
        id: 'init5-day1-product',
        typeLabel: 'Product',
        title: 'Appwrite Analytics',
        href: '/products/analytics',
        actionLabel: 'View product',
      },
      {
        id: 'init5-day1-docs',
        typeLabel: 'Docs',
        title: 'Appwrite Analytics documentation',
        href: '/docs/products/analytics',
        actionLabel: 'Visit docs',
      },
    ],
  },
  {
    day: 2,
    dateLabel: 'DECEMBER 1',
    weekdayLabel: 'TUESDAY, DECEMBER 1',
    films: [film('6b0ab42d477095ae3bf9', 'Appwrite Videos')],
    launchesFilmPlayer: true,
    title: 'Introducing Appwrite Videos',
    description: 'Transcode, stream, and caption video in your project.',
    longDescription:
      'Appwrite Videos brings upload, transcoding, streaming, and captions into the platform, so you can ship video without stitching together separate services.',
    icon: Video,
    visual: {
      mockVisualId: 'videos',
      imageAlt:
        'Video, built in: a launch keynote playing with a caption, in renditions from 2160p to 480p',
    },
    sessionCount: 1,
    headerNavCta: {
      label: 'Explore Appwrite Videos',
      href: '/products/videos',
      external: false,
    },
    resources: [
      {
        id: 'init5-day2-announce',
        typeLabel: 'Blog',
        title: 'Introducing Appwrite Videos',
        href: '/blog/post/introducing-appwrite-videos',
        actionLabel: 'Read article',
      },
      {
        id: 'init5-day2-product',
        typeLabel: 'Product',
        title: 'Appwrite Videos',
        href: '/products/videos',
        actionLabel: 'View product',
      },
      {
        id: 'init5-day2-docs',
        typeLabel: 'Docs',
        title: 'Appwrite Videos documentation',
        href: '/docs/products/videos',
        actionLabel: 'Visit docs',
      },
    ],
  },
  {
    day: 3,
    dateLabel: 'DECEMBER 2',
    weekdayLabel: 'WEDNESDAY, DECEMBER 2',
    films: [film('6b0aac9c50f56469a118', 'Appwrite Zero')],
    title: 'Introducing Appwrite Zero',
    description: 'A working Appwrite project, no signup needed.',
    longDescription:
      'Appwrite Zero hands you a ready-to-use Appwrite project without an account, so you or your agent can start building right away and claim the project when you want to keep it.',
    icon: ZERO_PRODUCT_ICON,
    visual: {
      mockVisualId: 'zero',
      imageAlt:
        'Build first, sign up later: an agent builds a task tracker on an Appwrite Zero project, ready to claim',
    },
    sessionCount: 1,
    headerNavCta: {
      label: 'Explore Appwrite Zero',
      href: '/zero',
      external: false,
    },
    resources: [
      {
        id: 'init5-day3-announce',
        typeLabel: 'Blog',
        title: 'Introducing Appwrite Zero',
        href: '/blog/post/introducing-appwrite-zero',
        actionLabel: 'Read article',
      },
      {
        id: 'init5-day3-engineering',
        typeLabel: 'Blog',
        title: 'How we made account-less Appwrite Cloud safe to run',
        href: '/blog/post/how-we-made-account-less-appwrite-cloud-safe-to-run',
        actionLabel: 'Read article',
      },
      {
        id: 'init5-day3-production',
        typeLabel: 'Blog',
        title: 'Take a claimed Appwrite Zero project to production',
        href: '/blog/post/take-a-claimed-appwrite-zero-project-to-production',
        actionLabel: 'Read article',
      },
      {
        id: 'init5-day3-product',
        typeLabel: 'Product',
        title: 'Appwrite Zero',
        href: '/zero',
        actionLabel: 'View product',
      },
      {
        id: 'init5-day3-docs',
        typeLabel: 'Docs',
        title: 'Appwrite Zero documentation',
        href: '/docs/zero',
        actionLabel: 'Visit docs',
      },
    ],
  },
  {
    day: 4,
    dateLabel: 'DECEMBER 3',
    weekdayLabel: 'THURSDAY, DECEMBER 3',
    title: 'Introducing Appwrite Monitors & Appwrite Beep',
    description: 'Know when your project needs you, wherever you are.',
    longDescription:
      'Appwrite Monitors alert you when project usage crosses a threshold, and Appwrite Beep, our mobile app, puts those alerts on your phone.',
    icon: BellRing,
    visual: {
      mockVisualId: 'monitors-beep',
      imageAlt:
        'Know when your project needs you: a bandwidth monitor triggered as usage crosses its threshold, and the alert arriving as a push from Appwrite Beep',
    },
    announcements: [
      {
        id: 'monitors',
        title: 'Introducing Appwrite Monitors',
        longDescription:
          'Appwrite Monitors alert you when your project crosses a threshold you set, like bandwidth nearing your plan, before it becomes a problem.',
        visual: {
          mockVisualId: 'monitors',
          imageAlt:
            'A bandwidth monitor triggered as usage crosses its 80% threshold',
        },
        films: [film('6b0aafc05f68481a3a83', 'Appwrite Monitors')],
        resources: [
          {
            id: 'init5-day4-monitors-announce',
            typeLabel: 'Blog',
            title: 'Introducing Appwrite Monitors',
            href: '/blog/post/introducing-appwrite-monitors',
            actionLabel: 'Read article',
          },
          {
            id: 'init5-day4-monitors-product',
            typeLabel: 'Product',
            title: 'Appwrite Monitors',
            href: '/products/monitors',
            actionLabel: 'View product',
          },
          {
            id: 'init5-day4-monitors-docs',
            typeLabel: 'Docs',
            title: 'Appwrite Monitors documentation',
            href: '/docs/products/monitors',
            actionLabel: 'Visit docs',
          },
        ],
      },
      {
        id: 'beep',
        title: 'Introducing Appwrite Beep',
        longDescription:
          'Appwrite Beep, our mobile app, brings updates from your projects to your phone: triggered monitors, failed certificates and what is new in Appwrite. You choose what reaches you.',
        visual: {
          mockVisualId: 'beep',
          imageAlt:
            'Project updates arriving on a phone as pushes from Appwrite Beep: a triggered monitor, a failed SSL certificate and an Appwrite launch',
        },
        films: [film('6b0aadf05c41fa7c2c99', 'Appwrite Beep')],
        resources: [
          {
            id: 'init5-day4-beep-announce',
            typeLabel: 'Blog',
            title: 'Introducing Appwrite Beep',
            href: '/blog/post/introducing-appwrite-beep',
            actionLabel: 'Read article',
          },
          {
            id: 'init5-day4-beep-product',
            typeLabel: 'Product',
            title: 'Appwrite Beep',
            href: '/products/beep',
            actionLabel: 'View product',
          },
          {
            id: 'init5-day4-beep-docs',
            typeLabel: 'Docs',
            title: 'Appwrite Beep documentation',
            href: '/docs/tooling/beep',
            actionLabel: 'Visit docs',
          },
        ],
      },
    ],
    sessionCount: 1,
    headerNavCta: {
      label: 'Explore Appwrite Monitors',
      href: '/products/monitors',
      external: false,
    },
    resources: [],
  },
  {
    day: 5,
    dateLabel: 'DECEMBER 4',
    weekdayLabel: 'FRIDAY, DECEMBER 4',
    films: [film('6b0ab1165d71ef4b60cf', 'Appwrite Reviews')],
    title: 'Introducing Appwrite Reviews',
    description: 'Code review for your Sites, Functions and repositories.',
    longDescription:
      'Appwrite Reviews reviews every pull request on your connected Sites and Functions, or on any repository you have on a Git provider Appwrite supports, and posts its findings on the pull request. We close the week with the grand prize draw.',
    icon: GitPullRequest,
    visual: {
      mockVisualId: 'reviews',
      imageAlt:
        'Every pull request, reviewed: Appwrite Reviews on Sites, Functions and repositories on GitHub, GitLab or Bitbucket, with a finding posted beside the lines it is about',
    },
    sessionCount: 1,
    headerNavCta: {
      label: 'Explore Appwrite Reviews',
      href: '/products/reviews',
      external: false,
    },
    resources: [
      {
        id: 'init5-day5-announce',
        typeLabel: 'Blog',
        title: 'Introducing Appwrite Reviews',
        href: '/blog/post/introducing-appwrite-reviews',
        actionLabel: 'Read article',
      },
      {
        id: 'init5-day5-product',
        typeLabel: 'Product',
        title: 'Appwrite Reviews',
        href: '/products/reviews',
        actionLabel: 'View product',
      },
      {
        id: 'init5-day5-docs',
        typeLabel: 'Docs',
        title: 'Appwrite Reviews documentation',
        href: '/docs/products/reviews',
        actionLabel: 'Visit docs',
      },
      {
        id: 'init5-day5-recap',
        typeLabel: 'Blog',
        title: 'Init 5 recap',
        href: '/init',
        actionLabel: 'Coming soon',
      },
    ],
  },
  {
    // A surprise after the week: off the page until day 5, locked that day.
    day: 6,
    label: 'One more thing',
    surprise: true,
    dateLabel: 'DECEMBER 5',
    weekdayLabel: 'SATURDAY, DECEMBER 5',
    films: [film('6b140302c0f813a014bb', 'TablesDB')],
    title: "What's next for TablesDB",
    description:
      'Joins, aggregates and grouping in one query, and faster on every engine.',
    longDescription:
      'Join up to eight tables, aggregate rows with count, sum, average and more, and group the results, all in a single query. Plus Query.relationship(), new spatial operators, Query.page(), a query builder, and createQuery on TablesDB, DocumentsDB and VectorsDB. And it is faster on every engine: filtering by thousands of IDs is up to 28× faster, and writing a thousand rows at once takes about half the time.',
    icon: Table2,
    visual: {
      mockVisualId: 'tablesdb',
      imageAlt:
        'More from your tables: orders joined to customers and grouped by country, with order counts and revenue, from one TablesDB query',
    },
    sessionCount: 0,
    headerNavCta: {
      label: 'Explore TablesDB',
      href: '/docs/products/databases/tablesdb',
      external: false,
    },
    resources: [
      {
        id: 'init5-day6-announce',
        typeLabel: 'Blog',
        title: 'Announcing joins and aggregations in TablesDB',
        href: '/blog/post/announcing-tablesdb-joins-and-aggregations',
        actionLabel: 'Read article',
      },
      {
        id: 'init5-day6-docs',
        typeLabel: 'Docs',
        title: 'TablesDB documentation',
        href: '/docs/products/databases/tablesdb',
        actionLabel: 'Visit docs',
      },
    ],
  },
]

/**
 * Init 5 week schedule (Pacific Time, PST in November): one Discord launch
 * event each weekday, then a single Reddit AMA on Saturday.
 */
export const INIT_NOV_2026_SCHEDULE: LaunchEventScheduleItem[] = [
  {
    id: 'sched-nov5-analytics',
    day: 1,
    platform: 'discord',
    title: 'Appwrite Analytics launch event',
    startsAt: '2026-11-30T08:00:00-08:00',
    isLive: true,
    href: INIT_DISCORD_EVENT_HREFS[1],
  },
  {
    id: 'sched-nov5-videos',
    day: 2,
    platform: 'discord',
    title: 'Appwrite Videos launch event',
    startsAt: '2026-12-01T08:00:00-08:00',
    isLive: true,
    href: INIT_DISCORD_EVENT_HREFS[2],
  },
  {
    id: 'sched-nov5-zero',
    day: 3,
    platform: 'discord',
    title: 'Appwrite Zero launch event',
    startsAt: '2026-12-02T08:00:00-08:00',
    isLive: true,
    href: INIT_DISCORD_EVENT_HREFS[3],
  },
  {
    id: 'sched-nov5-monitors',
    day: 4,
    platform: 'discord',
    title: 'Appwrite Monitors & Appwrite Beep launch event',
    startsAt: '2026-12-03T08:00:00-08:00',
    isLive: true,
    href: INIT_DISCORD_EVENT_HREFS[4],
  },
  {
    id: 'sched-nov5-finale',
    day: 5,
    platform: 'discord',
    title: 'Appwrite Reviews launch, plus the finale',
    startsAt: '2026-12-04T08:00:00-08:00',
    isLive: true,
    href: INIT_DISCORD_EVENT_HREFS[5],
  },
  {
    id: 'sched-nov5-ama',
    day: 6,
    platform: 'reddit',
    title: 'Init 5 AMA',
    startsAt: '2026-12-05T05:30:00-08:00',
    href: 'https://www.reddit.com/r/appwrite/s/xXay2c2gjK',
  },
]

export const INIT_NOV_2026_PRIZES: LaunchEventPrizes = {
  sectionTitle: 'Prizes and giveaways',
  sectionDescription:
    'Daily swag on days 1-4. Share your ticket on social to enter the day 5 grand prize.',
  dailyHeading: 'Daily swag giveaways',
  dailyPrizeLabel: 'Appwrite Init swag',
  grandPrizeHeading: 'Grand prize',
  dailyGiveaways: [
    {
      day: 1,
      dateLabel: 'NOVEMBER 30',
      scheduleItemId: 'sched-nov5-analytics',
      sessionTitle: 'Appwrite Analytics launch event',
      platform: 'discord',
      href: INIT_DISCORD_EVENT_HREFS[1],
      prizeDescription: 'Init 5 hoodie and cap',
      presenceActivity: 'Hoodie and cap wishlist',
      // Init has no light theme: both themes show the image on its own dark ground.
      visual: {
        imageAlt: 'Day 1 giveaway: the Init 5 hoodie and the init_ cap',
        imageSrcLight: '/images/init/prize-day-1-swag-init-5.jpg',
        imageSrcDark: '/images/init/prize-day-1-swag-init-5.jpg',
      },
    },
    {
      day: 2,
      dateLabel: 'DECEMBER 1',
      scheduleItemId: 'sched-nov5-videos',
      sessionTitle: 'Appwrite Videos launch event',
      platform: 'discord',
      href: INIT_DISCORD_EVENT_HREFS[2],
      prizeDescription: 'Light Appwriter keyboard and desk mat',
      presenceActivity: 'Keyboard and desk mat envy',
      visual: {
        imageAlt:
          'Day 2 giveaway: a light Appwriter keyboard on the Init 5 desk mat',
        imageSrcLight: '/images/init/prize-day-2-swag-init-5.jpg',
        imageSrcDark: '/images/init/prize-day-2-swag-init-5.jpg',
      },
    },
    {
      day: 3,
      dateLabel: 'DECEMBER 2',
      scheduleItemId: 'sched-nov5-zero',
      sessionTitle: 'Appwrite Zero launch event',
      platform: 'discord',
      href: INIT_DISCORD_EVENT_HREFS[3],
      prizeDescription: 'Dark Appwriter keyboard, mug and stickers',
      presenceActivity: 'Keyboard, mug and sticker dreams',
      visual: {
        imageAlt:
          'Day 3 giveaway: a dark Appwriter keyboard, the Init 5 mug and the Init 5 sticker sheet',
        imageSrcLight: '/images/init/prize-day-3-swag-init-5.jpg',
        imageSrcDark: '/images/init/prize-day-3-swag-init-5.jpg',
      },
    },
    {
      day: 4,
      dateLabel: 'DECEMBER 3',
      scheduleItemId: 'sched-nov5-monitors',
      sessionTitle: 'Appwrite Monitors & Appwrite Beep launch event',
      platform: 'discord',
      href: INIT_DISCORD_EVENT_HREFS[4],
      prizeDescription: 'Init 5 tee, beanie and poster',
      presenceActivity: 'Tee, beanie and poster wishlist',
      visual: {
        imageAlt:
          'Day 4 giveaway: the Init 5 Five Days tee, the init_ beanie and the Init 5 poster',
        imageSrcLight: '/images/init/prize-day-4-swag-init-5.jpg',
        imageSrcDark: '/images/init/prize-day-4-swag-init-5.jpg',
      },
    },
  ],
  grandPrize: {
    day: 5,
    dateLabel: 'DECEMBER 4',
    scheduleItemId: 'sched-nov5-finale',
    sessionTitle: 'Appwrite Reviews launch, plus the finale',
    platform: 'discord',
    href: INIT_DISCORD_EVENT_HREFS[5],
    title: 'The full Init 5 swag collection',
    presenceActivity: 'Full swag collection dreams',
    description:
      'All eight pieces: hoodie, tee, cap, beanie, mug, sticker sheet, poster and desk mat.',
    eligibility: 'Share Init on social during the week to enter.',
    visual: {
      imageAlt:
        'The full Init 5 swag collection: hoodie, tee, cap, beanie, mug, sticker sheet, poster and desk mat, in front of the Init 5 mark',
      imageSrcLight: '/images/init/prize-grand-swag-init-5.jpg',
      imageSrcDark: '/images/init/prize-grand-swag-init-5.jpg',
    },
  },
}

import { DAY_MS, REWIND_YEAR, type RewindDates } from './dates'
import { distanceBetween, formatDistance, getRegion } from './places'
import {
  formatMultiplier,
  getBusiestMonth,
  getNext,
  getPeak,
  getStreak,
  getTenure,
  getTraffic,
  PRODUCT_LABELS,
} from './products'
import { resolveTier } from './tier'
import type {
  RewindAppId,
  RewindChoices,
  RewindData,
  RewindGoalId,
  RewindMilestone,
  RewindMilestoneKind,
  RewindProductId,
  RewindProject,
  RewindSlideId,
} from './types'

type Translate = (text: string) => string

export interface RewindSlide {
  id: RewindSlideId
  headline: string
  line?: string
  /** Slides with something to pick wait for the viewer instead of moving on. */
  waits?: boolean
}

export const MILESTONE_LABELS: Record<RewindMilestoneKind, string> = {
  created: 'Created project',
  web: 'Added a web app',
  mobile: 'Added a mobile app',
  table: 'Added first table',
  key: 'Added an API key',
  user: 'First user signed up',
  bucket: 'Added first bucket',
  function: 'Added first function',
  deploy: 'First deployment',
}

/** The milestone worth a headline, best first. */
const STEP_HEADLINES: [RewindMilestoneKind[], string][] = [
  [['user'], '{project} got its first user in {duration}.'],
  [['deploy'], '{project} had its first deployment in {duration}.'],
  [['table'], '{project} had its first database table in {duration}.'],
  [['web', 'mobile'], '{project} had its first app connected in {duration}.'],
  [['key'], '{project} had its first API key in {duration}.'],
]

export const GOALS: { id: RewindGoalId; label: string; line: string }[] = [
  {
    id: 'launch',
    label: 'Launch it',
    line: 'Deploy it and share a live link.',
  },
  {
    id: 'users',
    label: 'Get first users',
    line: 'Invite your first people to try it.',
  },
  {
    id: 'auth',
    label: 'Add sign-in',
    line: 'Set up accounts with Appwrite Auth.',
  },
  {
    id: 'agent',
    label: 'Connect an AI agent',
    line: 'Hook up your coding agent over MCP.',
  },
]

export interface RewindFramework {
  id: string
  label: string
  icon: string
}

const NATIVE: RewindFramework[] = [
  { id: 'flutter', label: 'Flutter', icon: '/icons/flutter.svg' },
  {
    id: 'react-native',
    label: 'React Native',
    icon: '/icons/react-native.svg',
  },
  { id: 'swift', label: 'Swift', icon: '/icons/swift.svg' },
  { id: 'kotlin', label: 'Kotlin', icon: '/icons/kotlin.svg' },
]
const WEB: RewindFramework[] = [
  { id: 'nextjs', label: 'Next.js', icon: '/icons/nextjs.svg' },
  { id: 'tanstack', label: 'TanStack', icon: '/icons/tanstack.svg' },
  { id: 'nuxt', label: 'Nuxt', icon: '/icons/nuxt.svg' },
  { id: 'svelte', label: 'Svelte', icon: '/icons/svelte.svg' },
]

export const APPS: Record<
  RewindAppId,
  {
    label: string
    /** How the app reads inside a sentence. */
    noun: string
    products: string
    /** The same products, one by one. */
    stack: string[]
    /** Only where picking one shapes the app. Anything else can be built with anything. */
    frameworks?: RewindFramework[]
  }
> = {
  mobile: {
    label: 'Mobile app',
    noun: 'mobile app',
    products: 'Auth, Databases, Storage, and Messaging',
    stack: ['Auth', 'Databases', 'Storage', 'Messaging'],
    frameworks: NATIVE,
  },
  saas: {
    label: 'SaaS web app',
    noun: 'SaaS web app',
    products: 'Auth, Databases, Functions, and Sites',
    stack: ['Auth', 'Databases', 'Functions', 'Sites'],
    frameworks: WEB,
  },
  store: {
    label: 'Online store',
    noun: 'online store',
    products: 'Auth, Databases, Storage, and Sites',
    stack: ['Auth', 'Databases', 'Storage', 'Sites'],
  },
  chat: {
    label: 'Chat app',
    noun: 'chat app',
    products: 'Auth, Databases, Realtime, and Messaging',
    stack: ['Auth', 'Databases', 'Realtime', 'Messaging'],
  },
  assistant: {
    label: 'AI assistant',
    noun: 'AI assistant',
    products: 'Auth, VectorsDB, Functions, and Storage',
    stack: ['Auth', 'VectorsDB', 'Functions', 'Storage'],
  },
  internal: {
    label: 'Internal tool',
    noun: 'internal tool',
    products: 'Auth, Teams, Databases, and Sites',
    stack: ['Auth', 'Teams', 'Databases', 'Sites'],
  },
}

/** Null until they pick one, since nobody has to. */
export function resolveFramework(
  choices: RewindChoices,
): RewindFramework | null {
  const { frameworks } = APPS[choices.app]
  return frameworks?.find((entry) => entry.id === choices.framework) ?? null
}

export function formatDuration(ms: number, t: Translate): string {
  const minutes = Math.max(1, Math.round(ms / 60_000))
  if (minutes < 60) {
    return minutes === 1
      ? t('1 minute')
      : t('{count} minutes').replace('{count}', String(minutes))
  }
  const hours = Math.round(ms / 3_600_000)
  if (hours < 48) {
    return hours === 1
      ? t('1 hour')
      : t('{count} hours').replace('{count}', String(hours))
  }
  return t('{count} days').replace('{count}', String(Math.round(ms / DAY_MS)))
}

export function formatShortDuration(ms: number, t: Translate): string {
  const minutes = Math.max(1, Math.round(ms / 60_000))
  if (minutes < 60) return t('{count} min').replace('{count}', String(minutes))
  const hours = Math.round(ms / 3_600_000)
  if (hours < 48) return t('{count} hr').replace('{count}', String(hours))
  return formatDuration(ms, t)
}

function stepHeadline(project: RewindProject) {
  for (const [kinds, headline] of STEP_HEADLINES) {
    const milestone = project.milestones.find((entry) =>
      kinds.includes(entry.kind),
    )
    if (milestone) return { milestone, headline }
  }
  return null
}

/** Up to five milestones, ending on the one in the headline. */
export function getStepMilestones(project: RewindProject): RewindMilestone[] {
  const target = stepHeadline(project)?.milestone
  if (!target) return []
  const [created, ...rest] = project.milestones
  const before = rest.filter(
    (entry) => entry !== target && entry.at <= target.at,
  )
  return [created, ...before.slice(-3), target]
}

/** Countries that need an article inside an English sentence. */
const ARTICLE_COUNTRIES = new Set(['US', 'GB', 'NL', 'PH', 'AE', 'CZ', 'DO'])

export function countryName(code: string, language: string): string {
  try {
    return (
      new Intl.DisplayNames([language], { type: 'region' }).of(code) ?? code
    )
  } catch {
    return code
  }
}

function countryInSentence(code: string, language: string): string {
  const name = countryName(code, language)
  return language === 'en' && ARTICLE_COUNTRIES.has(code) ? `the ${name}` : name
}

function possessive(name: string): string {
  return name.endsWith('s') ? `${name}'` : `${name}'s`
}

interface StoryContext {
  data: RewindData
  choices: RewindChoices
  t: Translate
  dates: RewindDates
  language: string
}

/** Keeps a date on one line inside a headline. */
const unbroken = (date: string) => date.replaceAll(' ', '\u00a0')

export function getFirstName(data: RewindData): string {
  return data.name.trim().split(/\s+/)[0] ?? ''
}

const PUBLIC_BETA = new Date(2023, 4, 2)

/** What Appwrite shipped since, from the public changelog. */
const TENURE_LINES: Record<number, string> = {
  2023: 'That was during public beta, {days} days ago. Since then, Appwrite shipped Messaging, Sites, and Appwrite 2.0.',
  2024: 'In the {days} days since, Appwrite shipped Sites, TablesDB, and Appwrite 2.0.',
  2025: 'In the {days} days since, Appwrite 2.0 arrived, along with Analytics, Videos, and Monitors during Init 5.',
}

function arrivalSlide({ data, t, dates, language }: StoryContext): RewindSlide {
  const year = data.joined.getFullYear()
  if (year < REWIND_YEAR) {
    const line = t(
      year <= 2022
        ? "Appwrite Cloud hadn't opened to the public yet. Yours is one of the very first accounts."
        : data.joined < PUBLIC_BETA
          ? 'That was {days} days ago, before the public beta opened on May 2.'
          : TENURE_LINES[year],
    ).replace('{days}', getTenure(data).days.toLocaleString(language))
    return {
      id: 'tenure',
      headline: t('You joined Appwrite Cloud in {month}.').replace(
        '{month}',
        unbroken(dates.month(data.joined)),
      ),
      line,
    }
  }
  const line =
    data.consoleDays === null || data.consoleDays < 1
      ? t(
          'That was the day you opened your account. Glad to have you on Appwrite.',
        )
      : data.consoleDays === 1
        ? t('You opened the Console to get started. Welcome to Appwrite.')
        : t(
            "Since then, you've used the Console on {count} different days.",
          ).replace('{count}', String(data.consoleDays))
  return {
    id: 'arrival',
    headline: t('You joined Appwrite on {date}.').replace(
      '{date}',
      unbroken(dates.full(data.joined)),
    ),
    line,
  }
}

function stepsSlide(
  project: RewindProject,
  { t, dates }: StoryContext,
): RewindSlide | null {
  const target = stepHeadline(project)
  if (!target || project.createdAt.getFullYear() !== REWIND_YEAR) return null
  const elapsed = target.milestone.at.getTime() - project.createdAt.getTime()
  // In an organization they created it is theirs, whoever else is in it.
  const isTeams = project.isShared && !project.isOwn
  const line = !project.isFirst
    ? undefined
    : elapsed < 2 * DAY_MS
      ? t(
          isTeams
            ? "Your team created its first project on {date}, and it didn't stay empty for long."
            : "You created your first project on {date}, and it didn't stay empty for long.",
        )
      : t(
          isTeams
            ? 'Your team created its first project on {date}, and started building it out from there.'
            : 'You created your first project on {date}, and started building it out from there.',
        )
  return {
    id: 'steps',
    headline: t(target.headline)
      .replace('{project}', project.name)
      .replace('{duration}', formatDuration(elapsed, t)),
    line: line?.replace('{date}', dates.day(project.createdAt)),
  }
}

const productList = (
  products: RewindProductId[],
  { t, language }: StoryContext,
) =>
  new Intl.ListFormat(language, { type: 'conjunction' }).format(
    products.map((id) => t(PRODUCT_LABELS[id])),
  )

function productsSlide(
  project: RewindProject,
  context: StoryContext,
): RewindSlide | null {
  const { t } = context
  const { split, products } = project
  const [lead, second] = split
  if (lead) {
    return {
      id: 'products',
      headline: t(
        !second
          ? 'All traffic in {project} went to {product}.'
          : lead.percent >= 50
            ? '{product} handled {percent}% of traffic in {project}.'
            : '{product} led traffic in {project} at {percent}%.',
      )
        .replace('{product}', t(PRODUCT_LABELS[lead.id]))
        .replace('{percent}', String(lead.percent))
        .replace('{project}', project.name),
      line: second
        ? t('{product} came next at {percent}%.')
            .replace('{product}', t(PRODUCT_LABELS[second.id]))
            .replace('{percent}', String(second.percent))
        : undefined,
    }
  }
  if (!products.length) return null
  return {
    id: 'products',
    headline: t(
      products.length === 1
        ? '{project} has {product} set up.'
        : '{project} has {products} set up.',
    )
      .replace('{project}', project.name)
      .replace('{product}', t(PRODUCT_LABELS[products[0]]))
      .replace('{products}', productList(products, context)),
  }
}

function agentSlide({ data, t, dates }: StoryContext): RewindSlide | null {
  const { agent, cli } = data
  if (!agent) return null
  const day = (date: Date) =>
    date.getFullYear() === REWIND_YEAR ? dates.day(date) : dates.full(date)
  const after = agent.at.getTime() - agent.createdAt.getTime()
  const lines = [
    agent.at.toDateString() === agent.createdAt.toDateString()
      ? t(
          agent.isShared
            ? 'That was the same day your team created {project}.'
            : 'That was the same day you created {project}.',
        )
      : t(
          agent.isShared
            ? 'That was {duration} after your team created {project}.'
            : 'That was {duration} after you created {project}.',
        ).replace('{duration}', formatDuration(after, t)),
  ]
  if (cli) {
    lines.push(
      t(
        cli.isShared
          ? 'Your team also installed the Appwrite CLI on {date}.'
          : 'You also installed the Appwrite CLI on {date}.',
      ).replace('{date}', day(cli.at)),
    )
  }
  return {
    id: 'agents',
    headline: t(
      agent.isShared
        ? 'Your team connected an AI coding agent on {date}.'
        : 'You connected an AI coding agent on {date}.',
    ).replace('{date}', unbroken(day(agent.at))),
    line: lines.join(' ').replace('{project}', agent.project),
  }
}

/** A day this far above the average is worth a headline of its own. */
const SPIKE = 1.5
/** Below this share, how many days had traffic is nothing to celebrate. */
const MOSTLY = 0.6

function daysSlide(
  project: RewindProject,
  { t, dates, language }: StoryContext,
): RewindSlide | null {
  const peak = getPeak(project)
  if (!peak) return null
  const date = unbroken(dates.day(peak.date))
  return {
    id: 'days',
    headline:
      peak.multiplier >= SPIKE
        ? t(
            '{project} traffic reached {multiplier}× its daily average on {date}.',
          )
            .replace('{project}', project.name)
            .replace(
              '{multiplier}',
              formatMultiplier(peak.multiplier, language),
            )
            .replace('{date}', date)
        : t('{date} was {project} busiest recent day.')
            .replace('{date}', date)
            .replace(
              '{project}',
              language === 'en' ? possessive(project.name) : project.name,
            ),
    line:
      peak.active === peak.total
        ? t('Requests kept coming in every day since {date}.').replace(
            '{date}',
            unbroken(dates.day(peak.from)),
          )
        : peak.active / peak.total >= MOSTLY
          ? t('Traffic came in on {active} of {total} days.')
              .replace('{active}', String(peak.active))
              .replace('{total}', String(peak.total))
          : peak.run >= 3
            ? t(
                'The longest stretch brought {count} straight days of requests.',
              ).replace('{count}', String(peak.run))
            : undefined,
  }
}

function shipsSlide({ data, t, dates }: StoryContext): RewindSlide | null {
  const { days, isRecent, isShared } = data.ships
  const last = days.at(-1)
  if (!last) return null
  if (days.length === 1) {
    return {
      id: 'ships',
      headline: t(
        isShared ? 'Your team deployed on {date}.' : 'You deployed on {date}.',
      ).replace('{date}', unbroken(dates.day(last.date))),
    }
  }
  const streak = getStreak(days)
  const month = isRecent ? null : getBusiestMonth(days)
  return {
    id: 'ships',
    headline: t(
      isRecent
        ? isShared
          ? 'Your team deployed on {count} of the last 90 days.'
          : 'You deployed on {count} of the last 90 days.'
        : isShared
          ? 'Your team deployed on {count} days in 2026.'
          : 'You deployed on {count} days in 2026.',
    ).replace('{count}', String(days.length)),
    line:
      streak && streak.length >= 3
        ? t(
            isShared
              ? 'The longest streak was {count} days in a row, ending {date}.'
              : 'Your longest streak was {count} days in a row, ending {date}.',
          )
            .replace('{count}', String(streak.length))
            .replace('{date}', dates.day(streak.end))
        : month
          ? t(
              isShared
                ? '{month} was the busiest month for deployments.'
                : '{month} was your busiest month for deployments.',
            ).replace('{month}', dates.monthName(month))
          : t(
              isShared
                ? 'The latest deployment was on {date}.'
                : 'Your latest deployment was on {date}.',
            ).replace('{date}', dates.day(last.date)),
  }
}

/** Close enough to a data center to call it the same place. */
const NEARBY_KM = 150

function worldSlide({ data, t, language }: StoryContext): RewindSlide | null {
  const { project, home, sessionCountries } = data
  const [top, second] = project?.countries ?? []
  if (project && second) {
    return {
      id: 'world',
      headline: t('People in {count} countries used {project}.')
        .replace('{count}', String(project.countries.length))
        .replace('{project}', project.name),
      line: t('The largest share came from {country} at {percent}%.')
        .replace('{country}', countryInSentence(top.id, language))
        .replace('{percent}', String(top.percent)),
    }
  }
  if (!home) return null
  const country = countryInSentence(home.country, language)
  const sessions =
    sessionCountries.length > 1
      ? t('Your Console sign-ins came from {count} countries.').replace(
          '{count}',
          String(sessionCountries.length),
        )
      : undefined
  const region = getRegion(project?.region)
  if (project && region && home.at) {
    const distance = distanceBetween(home.at, region.at)
    return {
      id: 'world',
      headline: t(
        distance < NEARBY_KM
          ? '{project} runs close to you in {city}.'
          : '{project} runs in {city}, {distance} from you.',
      )
        .replace('{project}', project.name)
        .replace('{city}', t(region.city))
        .replace(
          '{distance}',
          unbroken(formatDistance(distance, home.country, language)),
        ),
      line:
        sessions ??
        t('You build from {country}.').replace('{country}', country),
    }
  }
  return {
    id: 'world',
    headline: t(
      "You're representing {country} in the Appwrite community.",
    ).replace('{country}', country),
    line: sessions,
  }
}

const UNTRIED_LINES: Record<RewindProductId, string> = {
  auth: 'Auth brings sign-in, sessions, and user management to {project}.',
  databases: 'Databases stores and queries structured data for {project}.',
  storage: 'Storage handles file uploads, images, and downloads for {project}.',
  functions:
    'Functions runs backend code on demand or on a schedule for {project}.',
  sites: 'Sites builds and hosts web frontends for {project}.',
  messaging:
    'Messaging sends email, SMS, and push notifications from {project}.',
  realtime: 'Realtime pushes live updates to {project} as data changes.',
}

function nextSlide(
  project: RewindProject,
  { t, dates, language }: StoryContext,
): RewindSlide | null {
  const next = getNext(project)
  if (!next) return null
  if (next.kind === 'product') {
    return {
      id: 'next',
      headline: t('Try {product} when you are ready.').replace(
        '{product}',
        t(PRODUCT_LABELS[next.product]),
      ),
      line: t(UNTRIED_LINES[next.product]).replace('{project}', project.name),
    }
  }
  const number = (value: number) => value.toLocaleString(language)
  const reached = project.userMarks.at(-1)
  const first = project.milestones.find((entry) => entry.kind === 'user')
  const headline = reached
    ? t('{project} reached {milestone} users on {date}.')
        .replace('{milestone}', number(reached.count))
        .replace('{date}', unbroken(dates.day(reached.at)))
    : first
      ? t('The first user joined {project} on {date}.').replace(
          '{date}',
          unbroken(dates.day(first.at)),
        )
      : null
  if (!headline) return null
  return {
    id: 'next',
    headline: headline.replace('{project}', project.name),
    line: t('{remaining} more to reach {next}.')
      .replace('{remaining}', number(next.remaining))
      .replace('{next}', number(next.goal)),
  }
}

function questSlide(
  project: RewindProject,
  { t, dates }: StoryContext,
): RewindSlide {
  const table = project.milestones.find((entry) => entry.kind === 'table')
  return {
    id: 'quest',
    waits: true,
    headline: t(
      project.isShared
        ? 'Your team started {project} on {date}.'
        : 'You started {project} on {date}.',
    )
      .replace('{project}', project.name)
      .replace('{date}', unbroken(dates.day(project.createdAt))),
    line: table
      ? t(
          'Your first table was up {duration} later. The groundwork is already in place.',
        ).replace(
          '{duration}',
          formatDuration(table.at.getTime() - project.createdAt.getTime(), t),
        )
      : t('Your workspace is set up and ready for wherever you take it next.'),
  }
}

/** Starting a project here turns a Blueprint card into a Builder one. */
function startSlide({ data, t }: StoryContext): RewindSlide {
  const { project } = data
  if (project) {
    const isUpgraded = resolveTier(data) === 'builder'
    return {
      id: 'start',
      waits: true,
      headline: t(
        isUpgraded
          ? '{project} earned you the Builder card'
          : '{project} is waiting in the Console',
      ).replace('{project}', project.name),
      line: isUpgraded
        ? t(
            'Your 2027 Blueprint card is now a Builder card, ready to download and share.',
          )
        : undefined,
    }
  }
  const isBlueprint = resolveTier(data) === 'blueprint'
  return {
    id: 'start',
    waits: true,
    headline: t(
      isBlueprint
        ? 'Start your first project and earn the Builder card'
        : 'Start your first project today',
    ),
    line: isBlueprint
      ? t('Creating a project upgrades your 2027 Blueprint card to Builder.')
      : undefined,
  }
}

export function buildStory(context: StoryContext): RewindSlide[] {
  const { data, choices, t } = context
  const { project } = data
  const traffic = project ? getTraffic(project) : 'none'
  const opening: RewindSlide = {
    id: 'opening',
    waits: true,
    headline: getFirstName(data)
      ? t("{name}, here's your 2026 on Appwrite.").replace(
          '{name}',
          getFirstName(data),
        )
      : t("Here's your 2026 on Appwrite."),
  }
  const slides: (RewindSlide | null)[] = [opening, arrivalSlide(context)]

  if (project) {
    if (traffic !== 'none') slides.push(stepsSlide(project, context))
    slides.push(productsSlide(project, context))
  }
  slides.push(agentSlide(context))
  if (project && traffic === 'steady') slides.push(daysSlide(project, context))
  slides.push(shipsSlide(context), worldSlide(context))
  if (project && !project.isNew) {
    slides.push(
      traffic === 'none'
        ? questSlide(project, context)
        : nextSlide(project, context),
    )
  } else {
    const app = APPS[choices.app]
    const framework = resolveFramework(choices)
    slides.push({
      id: 'blueprint',
      waits: true,
      headline: t('What do you want to build in 2027?'),
      line: t(
        framework
          ? 'Start your {framework} {app} with {products}.'
          : 'Start your {app} with {products}.',
      )
        .replace('{framework}', framework?.label ?? '')
        .replace('{app}', t(app.noun))
        .replace('{products}', t(app.products)),
    })
    slides.push(startSlide(context))
  }

  slides.push({
    id: 'card',
    waits: true,
    headline: t('Your 2026 Rewind card is ready to share.'),
  })
  return slides.filter((slide) => slide !== null)
}

import { createRewindDates, dayOfYear, REWIND_YEAR } from './dates'
import {
  formatMultiplier,
  getBusiestMonth,
  getPeak,
  getStreak,
  getTenure,
  getTraffic,
  PRODUCT_IDS,
  PRODUCT_LABELS,
} from './products'
import { APPS, formatShortDuration, GOALS, resolveFramework } from './story'
import { resolveTier, TIERS } from './tier'
import type {
  RewindChoices,
  RewindData,
  RewindFormatId,
  RewindProductId,
  RewindStampId,
  RewindTierId,
  RewindTone,
  RewindTypeId,
} from './types'

type Translate = (text: string) => string

export const MAX_CARD_STAMPS = 4

export interface RewindStamp {
  id: RewindStampId
  name: string
  description: string
}

export interface RewindStat {
  id: string
  value: string
  label: string
}

/** One product on the card, with its share of the traffic when there is any. */
export interface RewindCardProduct {
  id: RewindProductId | null
  label: string
  percent: number | null
}

export interface RewindCard {
  format: RewindFormatId
  tier: RewindTierId
  tierLabel: string
  tone: RewindTone
  /** Empty when they left it off. */
  name: string
  tagline: string
  since: string
  project: string
  /** Strongest first: the first one is the big one. */
  stats: RewindStat[]
  /** Inside the ring when the numbers are off. */
  fallback: string
  products: { title: string; rows: RewindCardProduct[] }
  stamps: RewindStamp[]
}

const TYPES: Record<RewindTypeId, string> = {
  shipper: 'Shipper',
  data: 'Data architect',
  people: 'Community builder',
  logic: 'Systems builder',
  agent: 'Agent operator',
  global: 'Global builder',
  starter: 'Starter',
  planner: 'Planner',
}

/** Each habit scores from 0 to about 1, and the strongest one names them. */
function resolveType(data: RewindData): RewindTypeId {
  const { project } = data
  if (!project) return 'planner'
  const share = (...ids: RewindProductId[]) =>
    project.split.reduce(
      (sum, { id, percent }) => sum + (ids.includes(id) ? percent : 0),
      0,
    ) / 100
  const scores: [RewindTypeId, number][] = [
    ['starter', 0.2],
    ['shipper', data.ships.days.length / 45],
    ['data', share('databases') * 0.95],
    [
      'people',
      project.users >= 10
        ? Math.log10(project.users) / 5 + share('auth') * 0.6
        : 0,
    ],
    ['logic', share('functions', 'sites')],
    ['agent', data.agent ? 0.6 : 0],
    ['global', project.countries.length / 25],
  ]
  return scores.reduce((best, entry) => (entry[1] > best[1] ? entry : best))[0]
}

/** Stamps for products, in the order they fill the card. */
const PRODUCT_STAMPS: [RewindProductId, string][] = [
  ['realtime', 'Used Realtime in your project'],
  ['messaging', 'Reaches users with Appwrite Messaging'],
  ['functions', 'Runs serverless code with Appwrite Functions'],
  ['sites', 'Hosts on the web with Appwrite Sites'],
  ['databases', 'Used Databases in your project'],
  ['auth', 'Used Auth in your project'],
  ['storage', 'Used Storage in your project'],
]

export function getEarnedStamps(
  data: RewindData,
  choices: RewindChoices,
  t: Translate,
): RewindStamp[] {
  const stamps: RewindStamp[] = []
  const goal = GOALS.find((entry) => entry.id === choices.goal)
  const add = (id: RewindStampId, name: string, description: string) =>
    stamps.push({ id, name: t(name), description: t(description) })
  const { project, ships } = data

  // What they picked goes first, so it lands on the card.
  if (goal) add('goal', '2027 plan', goal.label)
  if (data.agent) add('agent', 'MCP agent', 'Connected an AI agent over MCP')
  if (ships.days.length >= 10) {
    add('shipper', 'Steady shipper', 'Deployed on 10 or more days')
  }
  if ((getStreak(ships.days)?.length ?? 0) >= 3) {
    add('streak', 'Deploy streak', 'Deployed 3 or more days in a row')
  }
  const first = project?.milestones[1]
  if (
    project?.isFirst &&
    first &&
    first.at.getTime() - project.createdAt.getTime() < 30 * 60_000
  ) {
    add('speed', 'Fast start', 'First project up in under 30 minutes')
  }
  if (project) {
    if (project.users >= 100) {
      add('users', '100 users', 'Reached 100 users in your app')
    }
    if (project.countries.length >= 5) {
      add('global', 'Global reach', 'Traffic arrived from 5 or more countries')
    }
    if ((getPeak(project)?.multiplier ?? 0) >= 3) {
      add('peak', 'Peak day', 'Reached 3× your normal daily traffic')
    }
    if (project.hasDomain) {
      add('domain', 'Custom domain', 'Connected a custom domain to a project')
    }
    if (project.hasGit) {
      add('git', 'Git deploys', 'Deploys straight from a Git repository')
    }
    for (const [id, description] of PRODUCT_STAMPS) {
      if (project.products.includes(id)) {
        add(id, PRODUCT_LABELS[id], description)
      }
    }
  }
  if (data.joined.getFullYear() <= 2023) {
    add('og', 'Early builder', 'Joined Appwrite Cloud in 2023 or earlier')
  }
  if (data.initTicket) {
    add('init', 'Init 5', 'Had a ticket for our launch week')
  }
  if (data.hasTeammates) {
    add('team', 'Built together', 'Builds in an organization with teammates')
  }
  if (data.sessionCountries.length > 1) {
    add('traveler', 'Traveler', 'Signed in from 2 or more countries')
  }
  if (data.phone) add('phone', 'On mobile', 'Signed in from a phone')
  if (data.passkey) add('passkey', 'Passkey', 'Enabled on your account')
  if ((!project || project.isNew) && !goal) {
    add('goal', '2027 plan', 'Picked what to build in 2027')
  }
  return stamps
}

export function getCardStampIds(
  earned: RewindStamp[],
  choices: RewindChoices,
): RewindStampId[] {
  const ids = earned.map((stamp) => stamp.id)
  const picked = choices.stamps?.filter((id) => ids.includes(id))
  return (picked ?? ids).slice(0, MAX_CARD_STAMPS)
}

/** Everything about their own year that fits in a few characters, best first. */
function getStats(
  data: RewindData,
  choices: RewindChoices,
  tier: RewindTierId,
  t: Translate,
  language: string,
): RewindStat[] {
  const dates = createRewindDates(language)
  const { project, ships, joined } = data
  const isNew = joined.getFullYear() === REWIND_YEAR
  const joinedStat = {
    id: 'joined',
    value: isNew ? dates.short(joined) : String(joined.getFullYear()),
    label: t('Joined Appwrite'),
  }
  const created = project &&
    project.createdAt.getFullYear() === REWIND_YEAR && {
      id: 'created',
      value: dates.short(project.createdAt),
      label: t('Project started'),
    }
  if (!project || project.isNew) {
    const framework = resolveFramework(choices)
    return [
      created || { id: 'next', value: '2027', label: t('Up next') },
      {
        id: 'app',
        value: t(APPS[choices.app].label),
        label: t('Planned for 2027'),
      },
      ...(framework
        ? [
            {
              id: 'framework',
              value: framework.label,
              label: t('Framework for 2027'),
            },
          ]
        : []),
      joinedStat,
    ]
  }

  const stats: RewindStat[] = []
  const add = (id: string, value: string | number, label: string) =>
    stats.push({ id, value: String(value), label: t(label) })
  const { years } = getTenure(data)
  const addTenure = () =>
    stats.push({
      id: 'tenure',
      value: String(years),
      label: `${t(years === 1 ? 'Year on' : 'Years on')} Appwrite`,
    })
  const isVeteran = years >= (tier === 'founder' ? 1 : 3)
  if (isVeteran) addTenure()
  const deployDays = ships.days.length
  if (deployDays >= 10) add('days', deployDays, 'Days deployed')
  const peak = project && getPeak(project)
  if (peak && peak.multiplier >= 1.5) {
    add(
      'peak',
      `${formatMultiplier(peak.multiplier, language)}×`,
      'Peak day vs average',
    )
  }
  if (deployDays > 0 && deployDays < 10) {
    add('days', deployDays, 'Days deployed')
  }
  const streak = getStreak(ships.days)?.length ?? 0
  if (streak >= 3) add('streak', streak, 'Deploy days in a row')
  const countries = project?.countries.length ?? 0
  if (countries >= 2) add('countries', countries, 'Countries reached')
  if (!isVeteran && years >= 1) addTenure()
  if (project && peak && getTraffic(project) === 'steady') {
    const active = Math.round((peak.active / peak.total) * 100)
    add('active', `${active}%`, 'Days with traffic')
  }
  if (data.agent?.at.getFullYear() === REWIND_YEAR) {
    add('agent', dates.short(data.agent.at), 'First AI agent')
  }
  const month = getBusiestMonth(ships.days)
  if (month) add('month', dates.monthName(month), 'Most deployments')
  const first = project?.milestones[1]
  if (project && first) {
    const wait = first.at.getTime() - project.createdAt.getTime()
    add('first', formatShortDuration(wait, t), 'Project setup time')
  }
  if (project && project.products.length > 1) {
    add('products', project.products.length, 'Products used')
  }
  if (created) stats.push(created)
  return [...stats, joinedStat]
}

function getProducts(
  { project }: RewindData,
  choices: RewindChoices,
  t: Translate,
): RewindCard['products'] {
  if (!project || project.isNew) {
    return {
      title: t('2027 plan'),
      rows: APPS[choices.app].stack.map((label) => ({
        id: PRODUCT_IDS.find((id) => PRODUCT_LABELS[id] === label) ?? null,
        label,
        percent: null,
      })),
    }
  }
  const hasSplit = project.split.length > 0 && choices.show.numbers
  return hasSplit
    ? {
        title: t('Traffic by product'),
        rows: project.split.map(({ id, percent }) => ({
          id,
          label: t(PRODUCT_LABELS[id]),
          percent,
        })),
      }
    : {
        title: t('Products set up'),
        rows: project.products.map((id) => ({
          id,
          label: t(PRODUCT_LABELS[id]),
          percent: null,
        })),
      }
}

export function buildCard({
  data,
  choices,
  t,
  language,
}: {
  data: RewindData
  choices: RewindChoices
  t: Translate
  language: string
}): RewindCard {
  const { show, format } = choices
  const tier = resolveTier(data)
  const earned = getEarnedStamps(data, choices, t)
  const { project } = data
  const dates = createRewindDates(language)

  return {
    format,
    tier,
    tierLabel: t(TIERS[tier].label),
    tone: TIERS[tier].tone,
    name: show.name ? data.name : '',
    tagline: t(TYPES[resolveType(data)]),
    since: t('On Appwrite since {month}').replace(
      '{month}',
      dates.month(data.joined),
    ),
    project: show.project && project ? project.name : '',
    stats: show.numbers ? getStats(data, choices, tier, t, language) : [],
    fallback: tier === 'blueprint' ? '2027' : '2026',
    products: show.stack
      ? getProducts(data, choices, t)
      : { title: '', rows: [] },
    stamps: show.stamps
      ? getCardStampIds(earned, choices).flatMap((id) => {
          const stamp = earned.find((entry) => entry.id === id)
          if (!stamp) return []
          // The plan itself says more than that there is one.
          return id === 'goal' && choices.goal
            ? { ...stamp, name: stamp.description }
            : stamp
        })
      : [],
  }
}

export interface RewindRing {
  arrive: number
  today: number
  /** Day of the year and how far that day stands out, 0 to 1. */
  events: [number, number][]
}

/** The year as a ring: lit from the day they arrived, with their real dates standing out. */
export function buildRing(
  data: RewindData,
  /** Off with the numbers on the card, since the marks show when they worked. */
  hasMarks = true,
): RewindRing {
  const inYear = (date: Date) => date.getFullYear() === REWIND_YEAR
  const sizes = new Map<number, number>()
  const add = (date: Date | null | undefined, size: number) => {
    if (!date || !inYear(date)) return
    const day = dayOfYear(date)
    sizes.set(day, Math.max(size, sizes.get(day) ?? 0))
  }
  const { project } = data
  // Deploy days stay low so the moments still stand out between them.
  for (const day of data.ships.days) add(day.date, 0.3)
  add(project?.createdAt, 0.35)
  project?.milestones.forEach((milestone, index) =>
    add(milestone.at, [0.35, 0.6, 0.75, 0.55, 0.9][index % 5]),
  )
  project?.userMarks.forEach((mark) => add(mark.at, 0.7))
  add(data.agent?.at, 0.9)
  add(project && getPeak(project)?.date, 1)
  if (data.initTicket) add(new Date(REWIND_YEAR, 10, 30), 0.65)
  return {
    arrive: inYear(data.joined) ? dayOfYear(data.joined) : 0,
    today: inYear(data.today) ? dayOfYear(data.today) : 364,
    events: hasMarks ? [...sizes].sort(([a], [b]) => a - b) : [],
  }
}

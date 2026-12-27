import type {
  RewindData,
  RewindDay,
  RewindProductId,
  RewindProject,
} from './types'

export const PRODUCT_LABELS: Record<RewindProductId, string> = {
  auth: 'Auth',
  databases: 'Databases',
  storage: 'Storage',
  functions: 'Functions',
  sites: 'Sites',
  messaging: 'Messaging',
  realtime: 'Realtime',
}

export const PRODUCT_IDS = Object.keys(PRODUCT_LABELS) as RewindProductId[]

export type RewindTraffic = 'steady' | 'none' | 'unknown'

/** Two busy days make no chart, so those projects get the 2027 slide instead. */
export function getTraffic(project: RewindProject): RewindTraffic {
  // No days at all means usage could not be read, which is not zero traffic.
  if (!project.days.length) return 'unknown'
  return project.days.filter((day) => day.total > 0).length > 2
    ? 'steady'
    : 'none'
}

/** The days the project existed for, which a daily average has to stick to. */
function livedDays(project: RewindProject): RewindDay[] {
  const start = new Date(project.createdAt)
  start.setHours(0, 0, 0, 0)
  return project.days.filter((day) => day.date >= start)
}

export interface RewindPeak {
  date: Date
  /** How many times the project's own daily average. */
  multiplier: number
  /** The first day there is usage for. */
  from: Date
  active: number
  total: number
  /** Most days in a row with traffic. */
  run: number
}

export function getPeak(project: RewindProject): RewindPeak | null {
  const days = livedDays(project)
  const sum = days.reduce((total, day) => total + day.total, 0)
  if (!sum) return null
  const best = days.reduce((top, day) => (day.total > top.total ? day : top))
  const busy = days.filter((day) => day.total > 0)
  return {
    date: best.date,
    from: days[0].date,
    multiplier: best.total / (sum / days.length),
    active: busy.length,
    total: days.length,
    run: getStreak(busy)?.length ?? 0,
  }
}

/** One decimal below ten, none above. */
export function formatMultiplier(value: number, language: string): string {
  return new Intl.NumberFormat(language, {
    maximumFractionDigits: value < 10 ? 1 : 0,
  }).format(value)
}

export interface RewindStreak {
  length: number
  end: Date
}

/** The longest run of days in a row. */
export function getStreak(days: RewindDay[]): RewindStreak | null {
  let best: RewindStreak | null = null
  let length = 0
  days.forEach((day, index) => {
    const previous = days[index - 1]?.date
    const next = previous && new Date(previous)
    next?.setDate(next.getDate() + 1)
    length = next?.toDateString() === day.date.toDateString() ? length + 1 : 1
    if (!best || length > best.length) best = { length, end: day.date }
  })
  return best
}

/** The month with the most deploy days, once there are a few to compare. */
export function getBusiestMonth(days: RewindDay[]): Date | null {
  const counts = new Map<number, number>()
  for (const { date } of days) {
    counts.set(date.getMonth(), (counts.get(date.getMonth()) ?? 0) + 1)
  }
  const [first, second] = [...counts].sort((a, b) => b[1] - a[1])
  if (!first || !second || first[1] === second[1]) return null
  return days.find((day) => day.date.getMonth() === first[0])?.date ?? null
}

export const USER_GOALS = [10, 100, 1000, 10_000, 100_000]
/** The API stops counting here. */
const MAX_COUNTED_USERS = 5000

export type RewindNext =
  | {
      kind: 'users'
      goal: number
      remaining: number
      /** How much of the way there, 0 to 1. */
      progress: number
    }
  | { kind: 'product'; product: RewindProductId }

/** Products suggested first when nothing points elsewhere. */
const SUGGESTED: RewindProductId[] = [
  'auth',
  'databases',
  'realtime',
  'storage',
  'functions',
  'messaging',
  'sites',
]

/** The one milestone still ahead: more users, or a product they have not used. */
export function getNext(project: RewindProject): RewindNext | null {
  const goal = USER_GOALS.find((count) => count > project.users)
  if (goal && project.users > 0 && project.users < MAX_COUNTED_USERS) {
    return {
      kind: 'users',
      goal,
      remaining: goal - project.users,
      progress: project.users / goal,
    }
  }
  const product = SUGGESTED.find((id) => !project.products.includes(id))
  return product ? { kind: 'product', product } : null
}

export interface RewindTenure {
  days: number
  years: number
}

export function getTenure({ joined, today }: RewindData): RewindTenure {
  const years =
    today.getFullYear() -
    joined.getFullYear() -
    (today.getMonth() < joined.getMonth() ||
    (today.getMonth() === joined.getMonth() &&
      today.getDate() < joined.getDate())
      ? 1
      : 0)
  return {
    days: Math.floor((today.getTime() - joined.getTime()) / 86_400_000),
    years,
  }
}

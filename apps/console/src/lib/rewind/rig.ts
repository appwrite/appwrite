import { useSyncExternalStore } from 'react'
import { addDays, DAY_MS, REWIND_YEAR } from './dates'
import { getRegion } from './places'
import { PRODUCT_IDS, USER_GOALS } from './products'
import type {
  RewindData,
  RewindDay,
  RewindMilestoneKind,
  RewindProductId,
  RewindProject,
  RewindShips,
} from './types'

/**
 * Debug rig for Rewind. Off, the page reads the signed-in account. On, every
 * slide reads these values instead, which the debug menu edits live.
 */
export interface RewindRig {
  enabled: boolean
  /** Moves on by itself. Off by default so sliders stay on one slide. */
  autoplay: boolean
  preset: RewindRigPresetId | null
  values: RewindRigValues
}

export interface RewindRigValues {
  name: string
  /** Days between January 1, 2022 and the day they joined. */
  joinedDay: number
  consoleDays: number
  isTeam: boolean
  isPaid: boolean
  hasTeammates: boolean
  /** ISO code, or an empty string when the country is unknown. */
  country: string
  hasAgent: boolean
  /** Days between August 1, 2025 and the first MCP connection. */
  agentDay: number
  hasProject: boolean
  projectName: string
  /** Day of 2026 the project was created. */
  projectDay: number
  /** Minutes after the project was created, or null when it never happened. */
  steps: Record<RewindRigStep, number | null>
  /** Products set up in the project, with or without traffic. */
  products: RewindProductId[]
  /** Weight of each product in the traffic. The page turns them into percents. */
  weights: Partial<Record<RewindProductId, number>>
  hasDomain: boolean
  hasGit: boolean
  /** Requests on a normal day. 0 is no traffic. */
  requests: number
  /** The busiest day against a normal one. */
  spike: number
  /** Share of days with traffic, in percent. */
  activeShare: number
  /** How many days ago the busiest day was. */
  busiestDaysAgo: number
  /** Days of usage the plan keeps. */
  usageDays: number
  /** Days with a deployment in 2026. */
  shipDays: number
  /** The longest run of them in a row. */
  shipStreak: number
  /** Countries with traffic. */
  countryCount: number
  region: string
  users: number
  hasCli: boolean
  /** Countries they are signed in from. */
  sessionCount: number
  initTicket: boolean
  passkey: boolean
  phone: boolean
}

export type RewindRigStep = Extract<
  RewindMilestoneKind,
  'web' | 'mobile' | 'table' | 'key' | 'user' | 'deploy'
>

export type RewindRigPresetId =
  | 'power'
  | 'builder'
  | 'quiet'
  | 'zero-traffic'
  | 'blueprint'
  | 'vip'
  | 'team'

const JOIN_EPOCH = new Date(2022, 0, 1)
const AGENT_EPOCH = new Date(2025, 7, 1)

const daysSince = (epoch: Date, year: number, month: number, day: number) =>
  Math.round((new Date(year, month, day).getTime() - epoch.getTime()) / DAY_MS)

export function rigToday(): Date {
  const now = new Date()
  return now.getFullYear() === REWIND_YEAR
    ? now
    : new Date(REWIND_YEAR, 11, 31, 12)
}

export const maxJoinedDay = () =>
  Math.floor((rigToday().getTime() - JOIN_EPOCH.getTime()) / DAY_MS)
export const maxAgentDay = () =>
  Math.floor((rigToday().getTime() - AGENT_EPOCH.getTime()) / DAY_MS)
export const joinedDate = (day: number) => addDays(JOIN_EPOCH, day)
export const agentDate = (day: number) => addDays(AGENT_EPOCH, day)
export const projectDate = (day: number) =>
  addDays(new Date(REWIND_YEAR, 0, 1), day)

const NO_STEPS: RewindRigValues['steps'] = {
  web: null,
  mobile: null,
  table: null,
  key: null,
  user: null,
  deploy: null,
}

const BASE: RewindRigValues = {
  name: 'Maya Chen',
  joinedDay: daysSince(JOIN_EPOCH, 2026, 2, 10),
  consoleDays: 41,
  isTeam: false,
  isPaid: false,
  hasTeammates: false,
  country: 'IN',
  hasAgent: true,
  agentDay: daysSince(AGENT_EPOCH, 2026, 6, 18),
  hasCli: true,
  sessionCount: 2,
  hasProject: true,
  projectName: 'Pocket Ledger',
  projectDay: 68,
  steps: { ...NO_STEPS, web: 4, table: 19, key: 26, user: 41 },
  products: ['auth', 'databases', 'storage', 'functions', 'sites', 'realtime'],
  weights: { databases: 61, auth: 21, functions: 12, storage: 6 },
  hasDomain: true,
  hasGit: true,
  requests: 5200,
  spike: 4.8,
  activeShare: 100,
  busiestDaysAgo: 37,
  usageDays: 200,
  shipDays: 64,
  shipStreak: 6,
  countryCount: 14,
  region: 'fra',
  users: 640,
  initTicket: true,
  passkey: true,
  phone: true,
}

export const REWIND_RIG_PRESETS: {
  id: RewindRigPresetId
  label: string
  description: string
  values: RewindRigValues
}[] = [
  {
    id: 'power',
    label: 'Power builder',
    description: 'Every slide, with traffic, deploys and an agent. VIP card.',
    values: BASE,
  },
  {
    id: 'builder',
    label: 'Solo builder',
    description: 'One live app with two products. Ink card.',
    values: {
      ...BASE,
      name: 'Jonas Weber',
      joinedDay: daysSince(JOIN_EPOCH, 2026, 5, 11),
      consoleDays: 23,
      country: 'DE',
      hasAgent: false,
      projectName: 'Party Planner',
      projectDay: 161,
      steps: { ...NO_STEPS, mobile: 6, table: 12, user: 190 },
      products: ['auth', 'databases'],
      weights: { databases: 74, auth: 26 },
      hasDomain: false,
      hasGit: false,
      hasCli: false,
      sessionCount: 1,
      requests: 420,
      spike: 2.6,
      busiestDaysAgo: 4,
      usageDays: 30,
      shipDays: 0,
      shipStreak: 0,
      countryCount: 1,
      users: 38,
      initTicket: false,
      passkey: false,
    },
  },
  {
    id: 'quiet',
    label: 'Quiet project',
    description: 'One product, a few requests a day.',
    values: {
      ...BASE,
      name: 'Lena Fischer',
      joinedDay: daysSince(JOIN_EPOCH, 2026, 8, 2),
      consoleDays: 12,
      country: 'FR',
      hasAgent: false,
      projectName: 'Trail Notes',
      projectDay: 245,
      steps: { ...NO_STEPS, web: 9, table: 31, deploy: 2900 },
      products: ['sites'],
      weights: { sites: 100 },
      hasDomain: false,
      hasGit: true,
      hasCli: false,
      sessionCount: 1,
      requests: 9,
      spike: 1.4,
      activeShare: 74,
      busiestDaysAgo: 9,
      usageDays: 30,
      shipDays: 7,
      shipStreak: 2,
      countryCount: 0,
      region: 'nyc',
      users: 0,
      initTicket: false,
      passkey: false,
    },
  },
  {
    id: 'zero-traffic',
    label: 'Project, no traffic',
    description: 'Celebrates the project and asks for a 2027 goal.',
    values: {
      ...BASE,
      name: 'Sam Okafor',
      joinedDay: daysSince(JOIN_EPOCH, 2026, 8, 16),
      consoleDays: 5,
      country: 'NG',
      hasAgent: false,
      projectName: 'Side Quest',
      projectDay: 260,
      steps: { ...NO_STEPS, table: 12 },
      products: ['databases'],
      weights: {},
      hasDomain: false,
      hasGit: false,
      hasCli: false,
      sessionCount: 1,
      requests: 0,
      usageDays: 30,
      shipDays: 0,
      shipStreak: 0,
      countryCount: 0,
      users: 0,
      initTicket: false,
      passkey: false,
      phone: false,
    },
  },
  {
    id: 'blueprint',
    label: 'No projects yet',
    description: 'Picks a 2027 app and can start it. Blueprint card.',
    values: {
      ...BASE,
      name: 'Priya Nair',
      joinedDay: daysSince(JOIN_EPOCH, 2026, 11, 4),
      consoleDays: 2,
      hasAgent: false,
      hasProject: false,
      products: [],
      weights: {},
      hasCli: false,
      sessionCount: 1,
      requests: 0,
      shipDays: 0,
      shipStreak: 0,
      countryCount: 0,
      users: 0,
      initTicket: false,
      passkey: false,
      phone: false,
    },
  },
  {
    id: 'vip',
    label: 'VIP',
    description: 'On Appwrite since the 2023 public beta. VIP card.',
    values: {
      ...BASE,
      name: 'Theo Lindqvist',
      joinedDay: daysSince(JOIN_EPOCH, 2023, 4, 2),
      consoleDays: 64,
      isPaid: true,
      hasTeammates: true,
      country: 'NL',
      hasAgent: false,
      projectName: 'Harbor Desk',
      projectDay: 39,
      steps: { ...NO_STEPS, web: 15, key: 48, deploy: 170 },
      products: ['databases', 'functions'],
      weights: { functions: 44, databases: 38 },
      hasCli: false,
      requests: 260,
      spike: 3.1,
      busiestDaysAgo: 13,
      shipDays: 7,
      shipStreak: 3,
      countryCount: 4,
      users: 112,
      phone: false,
    },
  },
  {
    id: 'team',
    label: 'Appwrite team',
    description: 'Verified @appwrite.io email. Gold card.',
    values: {
      ...BASE,
      name: 'Ada Moreau',
      joinedDay: daysSince(JOIN_EPOCH, 2022, 9, 6),
      consoleDays: 212,
      isTeam: true,
      isPaid: true,
      hasTeammates: true,
      country: 'ES',
      agentDay: daysSince(AGENT_EPOCH, 2025, 10, 12),
      projectName: 'Signal Garden',
      projectDay: 21,
      busiestDaysAgo: 2,
      shipDays: 118,
      shipStreak: 11,
      users: 2300,
      countryCount: 31,
    },
  },
]

export const DEFAULT_REWIND_RIG: RewindRig = {
  enabled: false,
  autoplay: false,
  preset: 'power',
  values: BASE,
}

const STORAGE_KEY = 'debug:rewind-2'
const listeners = new Set<() => void>()
let current: RewindRig | null = null

function read(): RewindRig {
  if (current) return current
  current = DEFAULT_REWIND_RIG
  if (typeof window === 'undefined') return current
  try {
    const stored = JSON.parse(localStorage.getItem(STORAGE_KEY) ?? 'null')
    if (stored && typeof stored === 'object') {
      current = {
        ...DEFAULT_REWIND_RIG,
        ...stored,
        values: { ...BASE, ...stored.values },
      }
    }
  } catch {
    // Unreadable storage falls back to the defaults.
  }
  return current ?? DEFAULT_REWIND_RIG
}

export function setRewindRig(update: Partial<RewindRig>): void {
  current = { ...read(), ...update }
  try {
    localStorage.setItem(STORAGE_KEY, JSON.stringify(current))
  } catch {
    // The rig still works for this visit.
  }
  listeners.forEach((listener) => listener())
}

/** Editing a value turns the rig on, so a slider never looks broken. */
export function setRewindRigValues(values: Partial<RewindRigValues>): void {
  const rig = read()
  setRewindRig({
    enabled: true,
    preset: null,
    values: { ...rig.values, ...values },
  })
}

export function useRewindRig(): RewindRig {
  return useSyncExternalStore(
    (listener) => {
      listeners.add(listener)
      return () => listeners.delete(listener)
    },
    read,
    () => DEFAULT_REWIND_RIG,
  )
}

const noise = (seed: number) => {
  const value = Math.sin(seed * 127.1 + 311.7) * 43758.5453
  return value - Math.floor(value)
}

function rigDays(values: RewindRigValues, today: Date): RewindDay[] {
  if (!values.requests) {
    return Array.from({ length: 30 }, (_, day) => ({
      date: addDays(today, day - 29),
      total: 0,
    }))
  }
  const lived =
    Math.floor(
      (today.getTime() - projectDate(values.projectDay).getTime()) / DAY_MS,
    ) + 1
  const count = Math.max(30, Math.min(values.usageDays, lived))
  const busiest = Math.max(0, count - 1 - values.busiestDaysAgo)
  const levels = Array.from({ length: count }, (_, day) => {
    if (day === busiest) return 0
    // The busiest day always counts, so luck only decides the others.
    if (noise(day) * 100 >= values.activeShare) return 0
    const week = (day + today.getDay()) % 7 < 2 ? 0.72 : 1
    return week * (0.7 + noise(day + 7) * 0.6) * (0.75 + (day / count) * 0.5)
  })
  const rest = levels.reduce((sum, level) => sum + level, 0)
  const longest = Math.max(...levels)
  // Solves for a peak that is `spike` times the average it is part of.
  const spike = Math.min(values.spike, count * 0.8)
  const peak = Math.max((spike * rest) / (count - spike), longest * 1.05, 0.2)
  return levels.map((level, day) => {
    const size = day === busiest ? peak : level
    return {
      date: addDays(today, day - count + 1),
      total: size ? Math.max(1, Math.round(size * values.requests)) : 0,
    }
  })
}

/** Deploy days spread over the time the project existed, with one long run. */
function rigShips(values: RewindRigValues, today: Date): RewindShips {
  const isRecent = values.usageDays <= 30 && !values.isPaid
  const first = Math.max(
    projectDate(values.projectDay).getTime(),
    isRecent ? today.getTime() - 89 * DAY_MS : 0,
  )
  const span = Math.floor((today.getTime() - first) / DAY_MS) + 1
  const count = Math.min(values.shipDays, span)
  const streak = Math.min(values.shipStreak, count)
  const start = Math.floor((span - streak) * 0.62)
  const on = new Set(Array.from({ length: streak }, (_, day) => start + day))
  const order = Array.from({ length: span }, (_, day) => day)
    .filter((day) => day < start - 1 || day > start + streak)
    .sort((a, b) => noise(a + 40) - noise(b + 40))
  const breaks = (day: number) =>
    streak > 0 && streak < 7 && on.has(day - 1) && on.has(day - 2)
  for (const day of order) {
    if (on.size >= count) break
    if (!breaks(day)) on.add(day)
  }
  return {
    isRecent,
    isShared: values.hasTeammates,
    days: [...on]
      .sort((a, b) => a - b)
      .map((day) => ({
        date: addDays(today, day - span + 1),
        total: 1 + Math.floor(noise(day + 90) ** 2 * 5),
      })),
  }
}

/** Countries in the order the test traffic uses them. */
export const RIG_COUNTRIES = [
  ...['IN', 'US', 'DE', 'NG', 'BR', 'FR', 'GB', 'ID', 'NL', 'JP', 'CA', 'ES'],
  ...['PL', 'KE', 'AU', 'IT', 'MX', 'PK', 'SE', 'EG', 'VN', 'TR', 'PH', 'AR'],
  ...['ZA', 'BD', 'PT', 'UA', 'KR', 'CO', 'MA', 'NZ', 'CL', 'FI', 'GH', 'PE'],
]

const HOMES: Record<string, [number, number]> = {
  IN: [18.52, 73.86],
  US: [30.27, -97.74],
  DE: [52.52, 13.4],
  NG: [6.52, 3.38],
  FR: [48.86, 2.35],
  NL: [52.37, 4.9],
  ES: [41.39, 2.17],
}

function toShares<Id extends string>(weights: [Id, number][]) {
  const sum = weights.reduce((total, [, weight]) => total + weight, 0)
  return weights
    .map(([id, weight]) => ({
      id,
      percent: Math.round((weight / Math.max(1, sum)) * 100),
    }))
    .sort((a, b) => b.percent - a.percent)
}

export function rigToRewindData(values: RewindRigValues): RewindData {
  const today = rigToday()
  const createdAt = projectDate(values.projectDay)
  createdAt.setHours(10)
  const milestones = Object.entries(values.steps)
    .flatMap(([kind, minutes]) =>
      minutes === null
        ? []
        : [
            {
              kind: kind as RewindRigStep,
              at: new Date(createdAt.getTime() + minutes * 60_000),
            },
          ],
    )
    .sort((a, b) => a.at.getTime() - b.at.getTime())
  const hasTraffic = values.requests > 0
  const age = today.getTime() - createdAt.getTime()
  const countries = [
    ...new Set([...(values.country ? [values.country] : []), ...RIG_COUNTRIES]),
  ].slice(0, values.countryCount)
  const agentAt = agentDate(values.agentDay)
  const project: RewindProject | null = values.hasProject
    ? {
        id: 'rig-project',
        name: values.projectName,
        createdAt,
        isFirst: true,
        isOwn: true,
        isShared: values.hasTeammates,
        region: getRegion(values.region) ? values.region : null,
        milestones: [{ kind: 'created', at: createdAt }, ...milestones],
        products: PRODUCT_IDS.filter((id) => values.products.includes(id)),
        split: hasTraffic
          ? toShares(
              values.products.flatMap((id): [RewindProductId, number][] =>
                values.weights[id] ? [[id, values.weights[id]]] : [],
              ),
            )
          : [],
        hasDomain: values.hasDomain,
        hasGit: values.hasGit,
        days: rigDays(values, today),
        countries: hasTraffic
          ? toShares(
              countries.map((id, index): [string, number] => [
                id,
                100 / (index + 1.4) ** 1.3,
              ]),
            )
          : [],
        users: values.users,
        userMarks: USER_GOALS.slice(0, 3)
          .filter((count) => count <= values.users)
          .map((count) => ({
            count,
            // Growth that speeds up, so the marks bunch towards today.
            at: new Date(
              createdAt.getTime() + age * 0.94 * (count / values.users) ** 0.4,
            ),
          })),
      }
    : null
  return {
    id: 'rig',
    name: values.name,
    today,
    joined: joinedDate(values.joinedDay),
    consoleDays: values.consoleDays,
    isTeam: values.isTeam,
    isPaid: values.isPaid,
    hasTeammates: values.hasTeammates,
    home: values.country
      ? { country: values.country, at: HOMES[values.country] ?? null }
      : null,
    sessionCountries: RIG_COUNTRIES.slice(0, values.sessionCount),
    agent:
      values.hasAgent && project
        ? {
            at: agentAt < createdAt ? createdAt : agentAt,
            project: project.name,
            createdAt,
            isShared: values.hasTeammates,
          }
        : null,
    cli:
      values.hasCli && project
        ? {
            at: new Date(createdAt.getTime() + age * 0.12),
            isShared: values.hasTeammates,
          }
        : null,
    project,
    ships: project
      ? rigShips(values, today)
      : { days: [], isRecent: true, isShared: false },
    initTicket: values.initTicket,
    passkey: values.passkey,
    phone: values.phone,
  }
}

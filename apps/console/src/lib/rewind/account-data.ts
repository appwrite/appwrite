import { queryOptions, type QueryClient } from '@tanstack/react-query'
import {
  Query,
  UsageEventDimension,
  UsageOrderBy,
  UsageOrderDirection,
  type Models,
} from '@appwrite.io/console'
import { endOfDay, startOfDay, subDays } from 'date-fns'
import { sdk } from '@/lib/appwrite/sdk'
import { readInitTicketPrefsFromAccountPrefs } from '@/lib/init/ticket-prefs'
import {
  accountPasskeysQueryOptions,
  accountSessionsQueryOptions,
} from '@/lib/react-query/hooks/auth'
import { localeQueryOptions } from '@/lib/react-query/hooks/locale'
import {
  fetchOrganizationProjects,
  organizationPlanQueryOptions,
  organizationsQueryOptions,
} from '@/lib/react-query/hooks/organizations'
import {
  DEFAULT_USAGE_CHART_INTERVAL,
  resolveUsageChartInterval,
} from '@/lib/usage/chart-interval'
import { getCloudRetentionLimit } from '@/lib/deployment-retention'
import { fetchProjectRealtimeConnectionsOverview } from '@/lib/usage/realtime-usage'
import { fetchProjectRequestsChartOverview } from '@/lib/usage/requests-events'
import {
  getUsageLogRetentionDaysFromPlan,
  getUsageLogRetentionHoursFromPlan,
} from '@/lib/usage/usage-log-retention'
import {
  parseCommunitySupportPrefs,
  type UserPrefs,
} from '@/lib/user-prefs-keys'
import {
  getPlanCanonicalFromRecord,
  type CanonicalPlanId,
} from '@/lib/utils/plan-filter'
import { DAY_MS, REWIND_YEAR } from './dates'
import type {
  RewindDay,
  RewindMilestone,
  RewindMilestoneKind,
  RewindProductId,
  RewindProject,
  RewindShare,
  RewindShips,
  RewindStoryData,
  RewindUserMark,
} from './types'

const PROJECTS_PAGE_SIZE = 100
/** Projects read at the same time, so big teams do not flood the API. */
const CONCURRENCY = 12
/** Projects per organization that can be the busiest one, by billed traffic. */
const BUSIEST_PER_ORGANIZATION = 12
/** The most the API returns at once. */
const BILLED_PAGE_SIZE = 10
const INIT_EVENT_ID = 'init-nov-2026'

interface Stage {
  at?: string
  status?: string
  actorType?: string
}

const DEPLOYMENTS = [
  'functions.createDeployment',
  'functions.createTemplateDeployment',
  'functions.createVcsDeployment',
  'sites.createDeployment',
  'sites.createTemplateDeployment',
  'sites.createVcsDeployment',
]

const MILESTONE_STAGES: Record<
  Exclude<RewindMilestoneKind, 'created'>,
  string[]
> = {
  web: ['project.createWebPlatform'],
  mobile: ['project.createAndroidPlatform', 'project.createApplePlatform'],
  table: [
    'tablesDB.createTable',
    'databases.createCollection',
    'documentsDB.createCollection',
    'vectorsDB.createCollection',
  ],
  key: ['project.createKey', 'organization.createProjectKey'],
  user: ['account.create', 'account.createAnonymousSession'],
  bucket: ['storage.createBucket'],
  function: ['functions.create'],
  deploy: DEPLOYMENTS,
}

/** Stage times come in UTC, sometimes without saying so. */
function parseStageTime(at: string | undefined): number {
  if (!at) return Number.NaN
  return Date.parse(at.includes('T') ? at : `${at.replace(' ', 'T')}Z`)
}

function readStages(project: Models.Project) {
  const stages = (project.onboarding ?? {}) as Record<string, Stage | undefined>
  const first = (match: (stage: string) => boolean): Date | null => {
    let earliest = Number.POSITIVE_INFINITY
    for (const [name, stage] of Object.entries(stages)) {
      if (!match(name) || stage?.status !== 'completed') continue
      // Backfilled stages carry the day of the backfill, not the real one.
      if (stage.actorType === 'hidden') continue
      const at = parseStageTime(stage.at)
      if (at < earliest) earliest = at
    }
    return Number.isFinite(earliest) ? new Date(earliest) : null
  }
  return {
    first,
    completed: Object.keys(stages).filter(
      (name) => stages[name]?.status === 'completed',
    ),
  }
}

/** The API answers "--" when it cannot place the visitor. */
function knownCountry(code: string | undefined): string | null {
  return code && code !== '--' ? code.toUpperCase() : null
}

interface Entry {
  project: Models.Project
  isOwn: boolean
  isShared: boolean
  plan: Models.BillingPlan | null
  /** Whether it can be the project with the most requests. */
  isContender: boolean
}

interface Measured extends Entry {
  days: RewindDay[]
}

/** Joining this soon after an organization appeared means having created it. */
const CREATOR_MS = 60_000

/** Whether they created this organization, and were not invited to it. */
async function isOwnOrganization(
  team: { $id: string; $createdAt: string },
  account: Models.User,
): Promise<boolean> {
  const { memberships } = await sdk.forConsole.teams.listMemberships({
    teamId: team.$id,
    queries: [Query.equal('userId', [account.$id]), Query.limit(1)],
  })
  const membership = memberships[0]
  return (
    membership?.userId === account.$id &&
    membership.roles.includes('owner') &&
    Date.parse(membership.$createdAt) - Date.parse(team.$createdAt) < CREATOR_MS
  )
}

async function mapProjects<T, R>(
  items: T[],
  read: (item: T) => Promise<R>,
): Promise<R[]> {
  const results = new Array<R>(items.length)
  let next = 0
  await Promise.all(
    Array.from({ length: Math.min(CONCURRENCY, items.length) }, async () => {
      while (next < items.length) {
        const index = next++
        results[index] = await read(items[index])
      }
    }),
  )
  return results
}

async function loadAllProjects(teamId: string): Promise<Models.Project[]> {
  const first = await fetchOrganizationProjects(teamId, 0, PROJECTS_PAGE_SIZE)
  const pages = Math.ceil((first.total ?? 0) / PROJECTS_PAGE_SIZE)
  const rest = await Promise.all(
    Array.from({ length: Math.max(0, pages - 1) }, (_, index) =>
      fetchOrganizationProjects(teamId, index + 1, PROJECTS_PAGE_SIZE),
    ),
  )
  return [first, ...rest].flatMap((page) => page.projects)
}

/**
 * The projects that can be the busiest one. Reading requests takes seconds per
 * project, so big organizations are narrowed down by the traffic that billing
 * already added up. Without that, every project stays in.
 */
async function findBusiest(
  team: { $id: string; billingAggregationId?: string },
  projects: Models.Project[],
): Promise<Models.Project[]> {
  const aggregationId = team.billingAggregationId
  if (projects.length <= BUSIEST_PER_ORGANIZATION || !aggregationId) {
    return projects
  }
  const pages = await Promise.all(
    Array.from(
      { length: Math.ceil(projects.length / BILLED_PAGE_SIZE) },
      (_, index) =>
        sdk.forConsole.organizations.getAggregation({
          organizationId: team.$id,
          aggregationId,
          limit: BILLED_PAGE_SIZE,
          offset: index * BILLED_PAGE_SIZE,
        }),
    ),
  )
  const traffic = new Map(
    pages
      .flatMap((page) => page.breakdown)
      .map((row) => [
        row.$id,
        Number(
          row.resources.find(({ resourceId }) => resourceId === 'bandwidth')
            ?.value,
        ) || 0,
      ]),
  )
  const billed = (project: Models.Project) => traffic.get(project.$id) ?? 0
  // A billing cycle that just started has nothing to go by yet.
  if (!projects.some(billed)) return projects
  return [...projects]
    .sort((a, b) => billed(b) - billed(a))
    .slice(0, BUSIEST_PER_ORGANIZATION)
}

async function settle<T>(promise: Promise<T>, fallback: T): Promise<T> {
  try {
    return await promise
  } catch {
    return fallback
  }
}

/** Usage goes back as far as the plan keeps it, within the year and the project. */
function usageRange(project: Models.Project, plan: Models.BillingPlan | null) {
  const now = new Date()
  const since = Math.max(
    new Date(REWIND_YEAR, 0, 1).getTime(),
    startOfDay(new Date(project.$createdAt)).getTime(),
    now.getTime() - (getUsageLogRetentionDaysFromPlan(plan) - 1) * DAY_MS,
  )
  const count = Math.min(
    365,
    Math.max(30, Math.floor((now.getTime() - since) / DAY_MS) + 1),
  )
  return {
    count,
    from: startOfDay(subDays(now, count - 1)),
    to: endOfDay(now),
  }
}

/** Requests in the last 30 days, which every plan keeps. */
async function loadRecentRequests(project: Models.Project): Promise<number> {
  const now = new Date()
  const { metrics } = await sdk
    .forProject(project.$id, project.region)
    .usage.listEvents({
      metrics: ['network.requests'],
      startAt: startOfDay(subDays(now, 29)).toISOString(),
      endAt: endOfDay(now).toISOString(),
    })
  return (metrics[0]?.points ?? []).reduce(
    (sum, point) => sum + (Number(point.value) || 0),
    0,
  )
}

async function loadDays(
  project: Models.Project,
  plan: Models.BillingPlan | null,
): Promise<RewindDay[]> {
  const { count, from, to } = usageRange(project, plan)
  const range = { from, to }
  const days = Array.from({ length: count }, (_, index) => ({
    date: startOfDay(subDays(to, count - 1 - index)),
    total: 0,
  }))
  const { chartPoints } = await fetchProjectRequestsChartOverview(
    project.$id,
    range,
    resolveUsageChartInterval(DEFAULT_USAGE_CHART_INTERVAL, range, plan),
    undefined,
    getUsageLogRetentionHoursFromPlan(plan),
  )
  const byDay = new Map(days.map((day) => [day.date.getTime(), day]))
  for (const point of chartPoints) {
    const day = byDay.get(startOfDay(point.day).getTime())
    if (day) day.total += point.total
  }
  // A longer window starts with the first request, never before it.
  const first = days.findIndex((day) => day.total > 0)
  return days.slice(Math.min(Math.max(0, first), days.length - 30))
}

const PRODUCT_OF_SERVICE: Record<string, RewindProductId> = {
  account: 'auth',
  users: 'auth',
  teams: 'auth',
  databases: 'databases',
  tablesdb: 'databases',
  documentsdb: 'databases',
  vectorsdb: 'databases',
  mysql: 'databases',
  postgresql: 'databases',
  mongo: 'databases',
  storage: 'storage',
  functions: 'functions',
  sites: 'sites',
  messaging: 'messaging',
  realtime: 'realtime',
}

/** The project's traffic grouped by one dimension, as whole percents. */
async function loadShares(
  project: Models.Project,
  plan: Models.BillingPlan | null,
  dimension: 'service' | 'country',
): Promise<RewindShare<string>[]> {
  const { from, to } = usageRange(project, plan)
  const { metrics } = await sdk
    .forProject(project.$id, project.region)
    .usage.listEvents({
      metrics: ['network.requests'],
      dimensions: [
        dimension === 'service'
          ? UsageEventDimension.Service
          : UsageEventDimension.Country,
      ],
      startAt: from.toISOString(),
      endAt: to.toISOString(),
      orderBy: UsageOrderBy.Value,
      orderDir: UsageOrderDirection.Desc,
      limit: 100,
    })
  const totals = new Map<string, number>()
  let all = 0
  for (const point of metrics[0]?.points ?? []) {
    const value = Number(point.value) || 0
    const raw = String(point[dimension] ?? '')
    const id =
      dimension === 'country'
        ? knownCountry(raw)
        : (PRODUCT_OF_SERVICE[raw.toLowerCase()] ?? null)
    // Requests without a product or a country still count towards the total.
    all += value
    if (id) totals.set(id, (totals.get(id) ?? 0) + value)
  }
  return [...totals]
    .map(([id, value]) => ({ id, percent: Math.round((value / all) * 100) }))
    .sort((a, b) => b.percent - a.percent)
}

const PRODUCT_STAGES: Record<RewindProductId, string[]> = {
  auth: ['account.', 'users.', 'teams.'],
  databases: [
    'tablesDB.',
    'databases.',
    'documentsDB.',
    'vectorsDB.',
    'mysql.',
    'postgresql.',
    'mongo.',
  ],
  storage: ['storage.'],
  functions: ['functions.'],
  sites: ['sites.'],
  messaging: ['messaging.'],
  realtime: [],
}

const PRODUCTS = Object.keys(PRODUCT_STAGES) as RewindProductId[]

const USER_MARKS = [10, 100, 1000]

async function loadUsers(
  project: Models.Project,
): Promise<Pick<RewindProject, 'users' | 'userMarks'>> {
  const { users } = sdk.forProject(project.$id, project.region)
  const { total } = await users.list({ queries: [Query.limit(1)] })
  const userMarks = await Promise.all(
    USER_MARKS.filter((count) => count <= total).map(
      async (count): Promise<RewindUserMark[]> => {
        const page = await users.list({
          queries: [
            Query.orderAsc('$createdAt'),
            Query.offset(count - 1),
            Query.limit(1),
          ],
          total: false,
        })
        const user = page.users[0]
        return user ? [{ count, at: new Date(user.$createdAt) }] : []
      },
    ),
  )
  return { users: total, userMarks: userMarks.flat() }
}

async function loadProject(
  { project, plan, days, isOwn, isShared }: Measured,
  isFirst: boolean,
): Promise<RewindProject> {
  const { completed } = readStages(project)
  const { from, to } = usageRange(project, plan)
  const [services, countries, users, rules, realtime] = await Promise.all([
    settle(loadShares(project, plan, 'service'), []),
    settle(loadShares(project, plan, 'country'), []),
    settle(loadUsers(project), { users: 0, userMarks: [] }),
    settle(
      sdk.forProject(project.$id, project.region).proxy.listRules({
        queries: [Query.equal('trigger', 'manual'), Query.limit(1)],
      }),
      null,
    ),
    settle(
      fetchProjectRealtimeConnectionsOverview(
        project.$id,
        { from, to },
        resolveUsageChartInterval(
          DEFAULT_USAGE_CHART_INTERVAL,
          { from, to },
          plan,
        ),
        { logRetentionHours: getUsageLogRetentionHoursFromPlan(plan) },
      ),
      null,
    ),
  ])
  const split = services as RewindShare<RewindProductId>[]
  return {
    id: project.$id,
    name: project.name,
    createdAt: new Date(project.$createdAt),
    isFirst,
    isOwn,
    isShared,
    region:
      project.region && project.region !== 'default' ? project.region : null,
    milestones: readMilestones(project),
    products: PRODUCTS.filter(
      (id) =>
        split.some((share) => share.id === id) ||
        completed.some((stage) =>
          PRODUCT_STAGES[id].some((prefix) => stage.startsWith(prefix)),
        ) ||
        (id === 'auth' && users.users > 0) ||
        (id === 'realtime' &&
          Boolean(realtime?.chartPoints.some((point) => point.total))),
    ),
    split: split.filter((share) => share.percent > 0),
    hasDomain: Boolean(rules?.total),
    hasGit: completed.some((stage) => stage.endsWith('.createVcsDeployment')),
    days,
    countries,
    ...users,
  }
}

async function loadDeployTimes(project: Models.Project, since: Date) {
  const { functions, sites } = sdk.forProject(project.$id, project.region)
  // A deployment also updates the function or site it belongs to.
  const active = [
    Query.greaterThanEqual('$updatedAt', since.toISOString()),
    Query.limit(1000),
  ]
  const deployments = [
    Query.select(['$id', '$createdAt', 'status', 'buildDuration']),
    Query.greaterThanEqual('$createdAt', since.toISOString()),
    Query.equal('status', 'ready'),
    Query.limit(1000),
  ]
  const [functionList, siteList] = await Promise.all([
    settle(functions.list({ queries: active, total: false }), null),
    settle(sites.list({ queries: active, total: false }), null),
  ])
  const lists = await Promise.all([
    ...(functionList?.functions ?? []).map((entry) =>
      settle(
        functions.listDeployments({
          functionId: entry.$id,
          queries: deployments,
          total: false,
        }),
        null,
      ),
    ),
    ...(siteList?.sites ?? []).map((entry) =>
      settle(
        sites.listDeployments({
          siteId: entry.$id,
          queries: deployments,
          total: false,
        }),
        null,
      ),
    ),
  ])
  return lists.flatMap((list) =>
    (list?.deployments ?? []).map((entry) => new Date(entry.$createdAt)),
  )
}

async function loadShips(entries: Entry[]): Promise<RewindShips> {
  const since = new Date(REWIND_YEAR, 0, 1)
  const deployed = (
    await mapProjects(entries, async ({ project, plan, isShared }) => ({
      plan,
      isShared,
      times: await settle(loadDeployTimes(project, since), []),
    }))
  ).filter(({ times }) => times.length > 0)
  // Some plans keep deployments for less than a year. Then all of them count
  // over the same recent days.
  const isRecent = deployed.some(
    ({ plan }) => (getCloudRetentionLimit(plan) ?? 365) < 365,
  )
  const from = isRecent ? startOfDay(subDays(new Date(), 89)) : since
  const times = deployed.flatMap((entry) => entry.times)
  const days = new Map<number, number>()
  for (const at of times) {
    if (at < from || at.getFullYear() !== REWIND_YEAR) continue
    const day = startOfDay(at).getTime()
    days.set(day, (days.get(day) ?? 0) + 1)
  }
  return {
    isRecent,
    isShared: deployed.some((entry) => entry.isShared),
    days: [...days]
      .sort(([a], [b]) => a - b)
      .map(([day, total]) => ({ date: new Date(day), total })),
  }
}

function readMilestones(project: Models.Project): RewindMilestone[] {
  const createdAt = new Date(project.$createdAt)
  const { first } = readStages(project)
  const rest = Object.entries(MILESTONE_STAGES).flatMap(([kind, stages]) => {
    const at = first((stage) => stages.includes(stage))
    return at && at >= createdAt
      ? [{ kind: kind as RewindMilestoneKind, at }]
      : []
  })
  return [
    { kind: 'created', at: createdAt },
    ...rest.sort((a, b) => a.at.getTime() - b.at.getTime()),
  ]
}

/** Education plans are free for students, so they do not count. */
const PAID_PLANS: CanonicalPlanId[] = ['start', 'pro', 'core', 'custom']

/** Every project they can see, newest first. */
async function loadEntries(
  queryClient: QueryClient,
  account: Models.User,
): Promise<Entry[]> {
  const organizations = await settle(
    queryClient.ensureQueryData(organizationsQueryOptions()),
    null,
  )
  const perTeam = await Promise.all(
    (organizations?.teams ?? []).map(async (team) => {
      const [{ projects, contenders }, isOwn, plan] = await Promise.all([
        loadAllProjects(team.$id).then(async (projects) => ({
          projects,
          contenders: new Set(
            await settle(findBusiest(team, projects), projects),
          ),
        })),
        settle(isOwnOrganization(team, account), false),
        settle(
          queryClient.ensureQueryData(organizationPlanQueryOptions(team.$id)),
          null,
        ),
      ])
      return projects.map((project) => ({
        project,
        plan: (plan ?? null) as Models.BillingPlan | null,
        isOwn,
        isShared: team.total > 1,
        isContender: contenders.has(project),
      }))
    }),
  )
  return perTeam
    .flat()
    .sort((a, b) => b.project.$createdAt.localeCompare(a.project.$createdAt))
}

async function loadRewindData(
  queryClient: QueryClient,
  account: Models.User,
): Promise<RewindStoryData> {
  const prefs = account.prefs as UserPrefs | undefined
  const [candidates, organizations, locale, passkeys, sessions] =
    await Promise.all([
      queryClient.ensureQueryData(entriesQueryOptions(queryClient, account)),
      settle(queryClient.ensureQueryData(organizationsQueryOptions()), null),
      settle(queryClient.ensureQueryData(localeQueryOptions()), null),
      settle(queryClient.ensureQueryData(accountPasskeysQueryOptions()), null),
      settle(queryClient.ensureQueryData(accountSessionsQueryOptions()), null),
    ])
  const teams = organizations?.teams ?? []
  // Their first project comes from an organization they created. Only without
  // one there does it come from an organization they were invited to.
  const first =
    candidates.filter((entry) => entry.isOwn).at(-1) ?? candidates.at(-1)
  // The story is about the project with the most requests, however old it is.
  const contenders = candidates.filter((entry) => entry.isContender)
  const requests =
    contenders.length > 1
      ? await mapProjects(contenders, ({ project: entry }) =>
          settle(loadRecentRequests(entry), 0),
        )
      : []
  const busiest = requests.indexOf(Math.max(...requests))
  const main = contenders.at(Math.max(0, busiest))
  const project = main
    ? await loadProject(
        { ...main, days: await settle(loadDays(main.project, main.plan), []) },
        main === first,
      )
    : null
  const firstStage = (name: string) =>
    candidates
      .flatMap(({ project: entry, isShared }) => {
        const at = readStages(entry).first((stage) => stage === name)
        return at
          ? [
              {
                at,
                project: entry.name,
                createdAt: new Date(entry.$createdAt),
                isShared,
              },
            ]
          : []
      })
      .sort((a, b) => a.at.getTime() - b.at.getTime())[0] ?? null
  const country = knownCountry(locale?.countryCode)
  const sessionList = sessions?.sessions ?? []
  const consoleDays = parseCommunitySupportPrefs(prefs).uniqueDayCount

  return {
    id: account.$id,
    name: account.name || account.email.split('@')[0] || '',
    today: new Date(),
    joined: new Date(account.registration || account.$createdAt),
    consoleDays: consoleDays > 0 ? consoleDays : null,
    isTeam:
      account.emailVerification &&
      account.email.toLowerCase().endsWith('@appwrite.io'),
    isPaid: candidates.some(
      ({ plan }) =>
        plan && PAID_PLANS.includes(getPlanCanonicalFromRecord(plan.$id, null)),
    ),
    hasTeammates: teams.some((team) => team.total > 1),
    home: country
      ? {
          country,
          at:
            typeof locale?.latitude === 'number' &&
            typeof locale.longitude === 'number'
              ? [locale.latitude, locale.longitude]
              : null,
        }
      : null,
    sessionCountries: [
      ...new Set(
        sessionList.flatMap(
          (session) => knownCountry(session.countryCode) ?? [],
        ),
      ),
    ],
    agent: firstStage('mcp.install'),
    cli: firstStage('cli.install'),
    project,
    initTicket:
      readInitTicketPrefsFromAccountPrefs(
        account.prefs as Record<string, unknown> | undefined,
        INIT_EVENT_ID,
      ) !== null,
    passkey: Boolean(passkeys?.total),
    phone: sessionList.some((session) => session.deviceName === 'smartphone'),
  }
}

/** The year does not change while someone watches it. */
const LOAD_ONCE = {
  staleTime: Number.POSITIVE_INFINITY,
  retry: false,
  refetchOnWindowFocus: false,
  refetchOnReconnect: false,
} as const

function entriesQueryOptions(queryClient: QueryClient, account: Models.User) {
  return queryOptions({
    queryKey: ['rewind', '2026', account.$id, 'projects'],
    queryFn: () => loadEntries(queryClient, account),
    ...LOAD_ONCE,
  })
}

export function rewindDataQueryOptions(
  queryClient: QueryClient,
  account: Models.User | null,
) {
  return queryOptions({
    queryKey: ['rewind', '2026', account?.$id ?? null],
    queryFn: () => loadRewindData(queryClient, account!),
    enabled: account !== null,
    ...LOAD_ONCE,
  })
}

/**
 * Deployments have to be read from every project, which takes a while for big
 * teams. They come late in the story, so it starts without them.
 */
export function rewindShipsQueryOptions(
  queryClient: QueryClient,
  account: Models.User | null,
) {
  return queryOptions({
    queryKey: ['rewind', '2026', account?.$id ?? null, 'ships'],
    queryFn: async () =>
      loadShips(
        await queryClient.ensureQueryData(
          entriesQueryOptions(queryClient, account!),
        ),
      ),
    enabled: account !== null,
    ...LOAD_ONCE,
  })
}

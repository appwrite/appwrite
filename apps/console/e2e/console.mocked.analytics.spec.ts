import type { Page, Request, Route } from '@playwright/test'
import { AnalyticsPropertyType, type Models } from '@appwrite.io/console'
import { expect, test } from './fixtures'

/**
 * Analytics property page: versions, event props, users and the events total,
 * plus the user identification setting.
 *
 * The Appwrite API is mocked at the network layer and the real console pages are
 * asserted.
 */

const NOW = new Date().toISOString()
const DAY_MS = 86_400_000
const LONG_AGO = new Date(Date.now() - 60 * DAY_MS).toISOString()
/** Before the default window, so the release history is its own request. */
const PROPERTY_CREATED_AT = new Date(Date.now() - 400 * DAY_MS).toISOString()

/** 02:00 UTC three days ago: the day before in the Americas, but the API counts it in its UTC day. */
const RECENT_RELEASE = (() => {
  const date = new Date(Date.now() - 3 * DAY_MS)
  date.setUTCHours(2, 0, 0, 0)
  return date.toISOString()
})()

/** `firstSeen` is in the API response before it is in the Console SDK model. */
function version(
  value: string,
  visitors: number,
  firstSeen: string | null,
): Models.AnalyticsMetric {
  return { ...row(value, visitors), firstSeen } as Models.AnalyticsMetric
}

// Ranked by visitors, as the API does: the older release has more users.
const APP_VERSIONS: Models.AnalyticsMetric[] = [
  version('1.1.0', 50, LONG_AGO),
  version('1.2.0', 8, RECENT_RELEASE),
]

const OWNER_ROLES = ['owner'] satisfies Models.Roles['roles']
const OWNER_SCOPES = [
  'projects.read',
  'projects.write',
  'analytics.read',
  'analytics.write',
  'billing.read',
  'monitors.write',
  'sites.read',
  'sites.write',
] satisfies Models.Roles['scopes']

const ACCOUNT = {
  $id: 'user000000000000000001',
  $createdAt: NOW,
  $updatedAt: NOW,
  name: 'Demo Operator',
  registration: NOW,
  status: true,
  labels: [],
  passwordUpdate: NOW,
  email: 'demo@example.com',
  phone: '',
  emailVerification: true,
  phoneVerification: false,
  mfa: false,
  prefs: {},
  targets: [],
  accessedAt: NOW,
} satisfies Partial<Models.User<Models.Preferences>>

const ORGANIZATION = {
  $id: 'org00000000000000000001',
  $createdAt: NOW,
  $updatedAt: NOW,
  name: 'Acme Docs',
  billingPlan: 'tier-0',
  billingEmail: ACCOUNT.email,
  status: 'active',
  prefs: {},
} satisfies Partial<Models.Organization<Models.Preferences>>

const PROJECT_ID = 'proj0000000000000000001'
const PROPERTY_ID = 'prop0000000000000000001'
const SITE_ID = 'site0000000000000000001'

const PROJECT = {
  $id: PROJECT_ID,
  $createdAt: NOW,
  $updatedAt: NOW,
  name: 'Acme Docs',
  teamId: ORGANIZATION.$id,
  region: 'default',
  status: 'active',
  services: [] as Models.Project['services'],
  authMethods: [] as Models.Project['authMethods'],
} satisfies Partial<Models.Project>

function property(
  identifyUsers: boolean,
  type?: AnalyticsPropertyType,
  createdAt: string = NOW,
) {
  return {
    $id: PROPERTY_ID,
    $createdAt: createdAt,
    $updatedAt: NOW,
    name: 'Acme site',
    domain: 'acme.example',
    enabled: true,
    allowedOrigins: ['*'],
    identifyUsers,
    ...(type ? { type } : {}),
    accessedAt: NOW,
    firstAccessedAt: NOW,
  } satisfies Partial<Models.AnalyticsProperty>
}

/** A site whose first analytics toggle links the property. */
function site(analyticsEnabled: boolean) {
  return {
    $id: SITE_ID,
    $createdAt: NOW,
    $updatedAt: NOW,
    name: 'Acme site',
    enabled: true,
    live: true,
    logging: true,
    framework: 'react',
    deploymentId: '',
    scopes: [],
    vars: [],
    analyticsEnabled,
    analyticsPropertyId: analyticsEnabled ? PROPERTY_ID : '',
  } satisfies Partial<Models.Site>
}

function row(
  value: string | null,
  visitors: number,
  extra: Partial<Models.AnalyticsMetric> = {},
): Models.AnalyticsMetric {
  return {
    value,
    date: null,
    visitors,
    sessions: visitors,
    events: visitors * 3,
    ...extra,
  }
}

const MESSAGING_MESSAGE = {
  $id: 'msg-sale',
  $createdAt: NOW,
  $updatedAt: NOW,
  providerType: 'push',
  topics: [],
  users: [],
  targets: [],
  deliveredTotal: 2400,
  data: { title: 'Black Friday sale', body: '30% off today' },
  status: 'sent',
}

/**
 * More Messaging pushes than the card lists, each a two-line row. Devices
 * opened `msg-spring` more often than they reported receiving it. Newest
 * first (by `sentHoursAgo`) is not the order by opens.
 */
const PUSH_MESSAGES = [
  {
    id: 'msg-spring',
    title: 'Spring launch',
    delivered: 36,
    received: 3,
    opened: 4,
    sentHoursAgo: 72,
  },
  {
    id: 'msg-security',
    title: 'Security update',
    delivered: 10,
    received: 5,
    opened: 2,
    sentHoursAgo: 120,
  },
  {
    id: 'msg-digest',
    title: 'Weekly digest',
    delivered: 8,
    received: 4,
    opened: 2,
    sentHoursAgo: 24,
  },
  {
    id: 'msg-price',
    title: 'Price drop',
    delivered: 10,
    received: 5,
    opened: 1,
    sentHoursAgo: 1,
  },
  // Data-only pushes, named as Messaging lists them: by the title their data
  // carries for the app, else by their data keys.
  {
    id: 'msg-shipped',
    data: { title: 'Order shipped', orderId: 'A-42' },
    delivered: 6,
    received: 3,
    opened: 1,
    sentHoursAgo: 168,
  },
  {
    id: 'msg-sync',
    data: { type: 'sync', scope: 'feed', version: '3', region: 'eu' },
    delivered: 6,
    received: 2,
    opened: 1,
    sentHoursAgo: 200,
  },
]

/** `user-a` is a project user; `user-b` was sent by a server and has none. */
const PROJECT_USER = {
  ...ACCOUNT,
  $id: 'user-a',
  name: 'Jane Cooper',
  email: 'jane@acme.example',
} satisfies Partial<Models.User<Models.Preferences>>

type MockOptions = {
  identifyUsers?: boolean
  /** More pages than a card shows, so its "Show more" dialog lists them. */
  manyPages?: boolean
  /** User IDs present in the data (sent by a server with an API key). */
  hasUsers?: boolean
  type?: AnalyticsPropertyType
  /** Prop keys an agent sends with its model_called and tool_called events. */
  agentProps?: boolean
  /** Install and push events from the mobile tracking SDKs. */
  mobileEvents?: boolean
  /** Push events break down into `PUSH_MESSAGES`, all sent with Messaging. */
  pushMessages?: boolean
  /** The project is at its plan's analytics property limit. */
  propertyLimitReached?: boolean
  /** The plan's `analyticsProperties`; the mocked project holds one property. */
  planPropertyLimit?: number
  /** Holds the plan-limit count (the limit-1 property list) until it resolves. */
  countGate?: Promise<void>
  /** The property has `SIGNUP_GOAL`. */
  goals?: boolean
  /** `appVersion` rows in the window, and since the property was created if different. */
  appVersions?: {
    window: Models.AnalyticsMetric[]
    history?: Models.AnalyticsMetric[]
  }
  /** Flags on every series response; not in the Console SDK model yet. */
  seriesHistory?: {
    summarized?: boolean
    summarizedExcluded?: boolean
    importedExcluded?: boolean
  }
  /** Start of imported history, which ends before the property was created. */
  importedSince?: string
  /** Limits `seriesHistory` to the comparison series, which ends before today. */
  seriesHistoryOnComparisonOnly?: boolean
}

const MOBILE_EVENT_COUNTS: Record<string, number> = {
  first_open: 1200,
  app_updated: 300,
  push_received: 5000,
  push_opened: 640,
}

const SIGNUP_GOAL = {
  $id: 'goal-signup',
  $createdAt: NOW,
  $updatedAt: NOW,
  propertyId: PROPERTY_ID,
  name: 'Signed up',
  type: 'event',
  eventName: 'signup',
  pagePath: '',
  queries: [],
}

type Annotation = {
  $id: string
  $createdAt: string
  $updatedAt: string
  propertyId: string
  date: string
  content: string
  userId: string
}

type Mock = {
  metrics: URL[]
  patches: Request[]
  annotations: Annotation[]
  siteAnalytics: Request[]
}

function corsHeaders(route: Route): Record<string, string> {
  const request = route.request()
  const origin = request.headers()['origin'] ?? 'http://localhost:4173'
  const requested = request.headers()['access-control-request-headers']
  return {
    'access-control-allow-origin': origin,
    'access-control-allow-credentials': 'true',
    'access-control-allow-methods': 'GET,POST,PUT,PATCH,DELETE,OPTIONS',
    'access-control-allow-headers':
      requested ?? 'content-type,x-appwrite-project,x-appwrite-response-format',
  }
}

/** The SDK sends arrays as `name[0]=…&name[1]=…`. */
function listParam(url: URL, name: string): string[] {
  return [...url.searchParams.entries()]
    .filter(([key]) => key.startsWith(`${name}[`))
    .map(([, value]) => value)
}

/** The one-row list the plan limit reads its property count from. */
function isPropertyCount(url: URL): boolean {
  return (
    url.pathname.endsWith('/analytics/properties') &&
    listParam(url, 'queries').some((query) => {
      const { method, values } = JSON.parse(query)
      return method === 'limit' && values[0] === 1
    })
  )
}

/** One identified user's last active bucket, hour-aligned like the API's. */
const USER_LAST_SEEN = new Date(
  Math.floor((Date.now() - 2 * 3_600_000) / 3_600_000) * 3_600_000,
).toISOString()

/** `user-a`'s own activity, answered whenever a request filters on it. */
function userMetricsFor(url: URL, dimension: string | undefined) {
  if (url.searchParams.get('interval')) {
    return [
      {
        ...row(null, 1, { sessions: 2, pageviews: 5, events: 9 }),
        date: new Date(Date.now() - 26 * 3_600_000).toISOString(),
      },
      {
        ...row(null, 1, { sessions: 1, pageviews: 3, events: 4 }),
        date: USER_LAST_SEEN,
      },
      { ...row(null, 0, { sessions: 0, pageviews: 0, events: 0 }), date: NOW },
    ]
  }
  // Every row is one visitor, so only events tell them apart.
  if (dimension === 'page')
    return [row('/pricing', 1, { events: 7 }), row('/docs', 1, { events: 12 })]
  if (dimension === 'eventName')
    return [row('pageview', 1, { events: 8 }), row('signup', 1, { events: 2 })]
  return []
}

function metricsFor(url: URL, options: MockOptions): Models.AnalyticsMetric[] {
  const dimension = listParam(url, 'dimensions')[0]
  const users = options.hasUsers ? 37 : 0
  const queries = listParam(url, 'queries').map((query) => JSON.parse(query))
  // A property with no identified traffic has nothing for any one user.
  if (queries.some((query) => query.attribute === 'userId'))
    return options.hasUsers ? userMetricsFor(url, dimension) : []
  // Conversion columns are in the API response before the Console SDK model.
  if (dimension === 'goal') {
    const goalRow = { goalId: SIGNUP_GOAL.$id, conversionRate: 10 }
    return [{ ...row('Signed up', 12), ...goalRow }]
  }
  if (url.searchParams.get('goalId') && !dimension) {
    const totals = { conversions: 12, conversionRate: 10 }
    return [{ ...row(null, 120), ...totals }]
  }
  const eventName = queries.find((query) => query.attribute === 'eventName')
    ?.values[0]
  if (eventName in MOBILE_EVENT_COUNTS) {
    if (!options.mobileEvents) return []
    if (url.searchParams.get('interval'))
      return [
        { ...row(null, 1), date: NOW, events: MOBILE_EVENT_COUNTS[eventName] },
      ]
    if (options.pushMessages)
      return PUSH_MESSAGES.map((message) =>
        row(message.id, message.received, {
          events:
            eventName === 'push_received' ? message.received : message.opened,
        }),
      )
    // Ranked by visitors, as the API does; opens disagree with that order.
    if (eventName === 'push_received')
      return [
        row('msg-launch', 9, { events: 900 }),
        row('msg-sale', 5, { events: 2000 }),
      ]
    return [
      row('msg-launch', 9, { events: 90 }),
      row('msg-sale', 5, { events: 500 }),
    ]
  }
  // One version's series, for the Releases card's adoption chart.
  const appVersion = queries.find(
    (query) =>
      query.method === 'equal' && query.attribute === 'props.appVersion',
  )?.values[0]
  if (url.searchParams.get('interval') && appVersion) {
    const release = (options.appVersions?.window ?? APP_VERSIONS).find(
      (metric) => metric.value === appVersion,
    )
    return release ? [{ ...release, value: null, date: NOW }] : []
  }
  if (url.searchParams.get('interval')) {
    return [
      { ...row(null, 120, { pageviews: 900, users }), date: NOW, events: 4321 },
    ]
  }
  if (!dimension) {
    return [
      row(null, 120, {
        events: 4321,
        pageviews: 900,
        users,
        visits: 150,
        bounceRate: 0.4,
        visitDuration: 60,
        viewsPerVisit: 2,
        engagementTime: 30,
      }),
    ]
  }
  if (dimension === 'props') {
    const propKey = url.searchParams.get('propKey')
    if (propKey === 'plan') return [row('pro', 40), row('team', 12)]
    if (propKey === 'source') return [row('ads', 9)]
    // Ranked by visitors, as the API does; events disagree with that order.
    if (propKey === 'model')
      return options.agentProps
        ? [
            row('gpt-5', 2, { events: 40 }),
            row('claude-sonnet-5-5', 1, { events: 900 }),
          ]
        : []
    if (propKey === 'tool') return []
    if (propKey === 'appVersion') {
      const versions = options.appVersions
      if (!versions) return APP_VERSIONS
      // The release history is read from the property's creation date.
      return url.searchParams.get('startAt') === PROPERTY_CREATED_AT
        ? (versions.history ?? versions.window)
        : versions.window
    }
    if (options.agentProps) return [row('model', 3), row('plan', 2)]
    return [row('plan', 52), row('source', 9)]
  }
  if (dimension === 'eventName' && options.importedSince)
    return [
      {
        ...row('pageview', 50),
        firstSeen: options.importedSince,
      } as Models.AnalyticsMetric,
    ]
  if (dimension === 'userId') {
    return options.hasUsers ? [row('user-a', 5), row('user-b', 2)] : []
  }
  if (dimension === 'page' && options.manyPages)
    return Array.from({ length: 12 }, (_, index) =>
      row(`/page-${index + 1}`, 40 - index),
    )
  if (dimension === 'browserVersion')
    return [row('141.0', 70), row('140.0', 20)]
  if (options.type === AnalyticsPropertyType.Mobile) {
    if (dimension === 'hostname') return [row('ios', 84), row('android', 16)]
    if (dimension === 'entryPage') return [row('/home', 30), row('', 10)]
    if (dimension === 'trafficType') return [row('human', 80), row('bot', 40)]
  }
  return []
}

/** Whether a metrics request filtered on `attribute` equal to `value`. */
function filtersOn(url: URL, attribute: string, value: string): boolean {
  return listParam(url, 'queries')
    .map((query) => JSON.parse(query))
    .some(
      (query) =>
        query.method === 'equal' &&
        query.attribute === attribute &&
        query.values[0] === value,
    )
}

/** Every `/v1` call, on any region host, is answered here; the app itself is served live. */
async function mockAppwriteApi(
  page: Page,
  options: MockOptions = {},
): Promise<Mock> {
  let identifyUsers = options.identifyUsers ?? false
  let siteAnalyticsEnabled = false
  const mock: Mock = {
    metrics: [],
    patches: [],
    annotations: [],
    siteAnalytics: [],
  }
  const localOrigin = new URL(String(test.info().project.use.baseURL)).origin

  await page.route('**/*', async (route) => {
    const request = route.request()
    const url = new URL(request.url())
    const apiPath = url.pathname.match(/^\/v1(\/.*)$/)?.[1]
    if (url.origin === localOrigin && !apiPath) return route.continue()

    const headers = corsHeaders(route)
    if (!apiPath || request.method() === 'OPTIONS') {
      return route.fulfill({ status: 204, headers })
    }
    const json = (status: number, body: unknown) =>
      route.fulfill({
        status,
        headers: { ...headers, 'content-type': 'application/json' },
        body: JSON.stringify(body),
      })

    if (apiPath === `/analytics/properties/${PROPERTY_ID}/metrics`) {
      mock.metrics.push(url)
      const metrics = metricsFor(url, options)
      const endAt = new Date(url.searchParams.get('endAt') ?? '').getTime()
      const flagged =
        url.searchParams.get('interval') &&
        (!options.seriesHistoryOnComparisonOnly || endAt < Date.now() - DAY_MS)
      return json(200, {
        total: metrics.length,
        metrics,
        ...(flagged ? options.seriesHistory : {}),
      })
    }
    if (apiPath === `/analytics/properties/${PROPERTY_ID}/goals`) {
      const goals = options.goals ? [SIGNUP_GOAL] : []
      return json(200, { total: goals.length, goals })
    }
    const annotationsPath = `/analytics/properties/${PROPERTY_ID}/annotations`
    if (apiPath === annotationsPath) {
      if (request.method() === 'POST') {
        const { annotationId, ...fields } = request.postDataJSON()
        const annotation = {
          $id: annotationId,
          $createdAt: NOW,
          $updatedAt: NOW,
          propertyId: PROPERTY_ID,
          userId: ACCOUNT.$id,
          ...fields,
        }
        mock.annotations.push(annotation)
        return json(201, annotation)
      }
      return json(200, {
        total: mock.annotations.length,
        annotations: mock.annotations,
      })
    }
    if (apiPath.startsWith(`${annotationsPath}/`)) {
      const id = apiPath.slice(annotationsPath.length + 1)
      const index = mock.annotations.findIndex((note) => note.$id === id)
      if (index === -1) {
        return json(404, {
          message: 'Analytics annotation not found',
          code: 404,
          type: 'analytics_annotation_not_found',
        })
      }
      if (request.method() === 'DELETE') {
        mock.annotations.splice(index, 1)
        return route.fulfill({ status: 204, headers })
      }
      mock.annotations[index] = {
        ...mock.annotations[index],
        ...request.postDataJSON(),
      }
      return json(200, mock.annotations[index])
    }
    if (apiPath === `/analytics/properties/${PROPERTY_ID}`) {
      if (request.method() === 'PATCH') {
        mock.patches.push(request)
        identifyUsers = request.postDataJSON().identifyUsers ?? identifyUsers
      }
      return json(
        200,
        property(
          identifyUsers,
          options.type,
          options.appVersions ? PROPERTY_CREATED_AT : NOW,
        ),
      )
    }
    if (apiPath === '/analytics/properties') {
      // Only the count waits: the full list answers at once.
      if (isPropertyCount(url)) await options.countGate
      return json(200, {
        total: 1,
        properties: [property(identifyUsers, options.type)],
      })
    }

    if (apiPath === `/sites/${SITE_ID}/analytics`) {
      mock.siteAnalytics.push(request)
      if (options.propertyLimitReached) {
        return json(402, {
          message:
            'You have reached the limit for analytics properties on this plan. Upgrade to increase the limit.',
          code: 402,
          type: 'analytics_property_limit_exceeded',
        })
      }
      siteAnalyticsEnabled = request.postDataJSON().enabled
      return json(200, site(siteAnalyticsEnabled))
    }
    if (apiPath === `/sites/${SITE_ID}`)
      return json(200, site(siteAnalyticsEnabled))
    // The rest of what the site settings loader waits for.
    if (apiPath.endsWith('/variables'))
      return json(200, { total: 0, variables: [] })
    if (apiPath === '/sites/frameworks')
      return json(200, { total: 0, frameworks: [] })
    if (apiPath === '/vcs/installations')
      return json(200, { total: 0, installations: [] })

    if (apiPath === `/organizations/${ORGANIZATION.$id}/plan`) {
      return json(200, {
        $id: ORGANIZATION.billingPlan,
        name: 'Free',
        analyticsProperties: options.planPropertyLimit ?? 0,
      })
    }

    // `msg-sale` was sent with Messaging; `msg-launch` by another sender.
    if (apiPath === '/messaging/messages') {
      const ids = listParam(url, 'queries')
        .map((query) => JSON.parse(query))
        .find((query) => query.attribute === '$id')?.values as
        | string[]
        | undefined
      const messages = options.pushMessages
        ? PUSH_MESSAGES.filter((message) => ids?.includes(message.id)).map(
            (message) => ({
              ...MESSAGING_MESSAGE,
              $id: message.id,
              deliveredTotal: message.delivered,
              deliveredAt: new Date(
                Date.now() - message.sentHoursAgo * 3_600_000,
              ).toISOString(),
              data: message.title
                ? { title: message.title, body: '' }
                : { title: '', body: '', data: message.data },
            }),
          )
        : ids?.includes('msg-sale')
          ? [MESSAGING_MESSAGE]
          : []
      return json(200, { total: messages.length, messages })
    }
    if (apiPath === '/users') {
      const ids = listParam(url, 'queries')
        .map((query) => JSON.parse(query))
        .find((query) => query.attribute === '$id')?.values as
        | string[]
        | undefined
      const users = ids?.includes(PROJECT_USER.$id) ? [PROJECT_USER] : []
      return json(200, { total: users.length, users })
    }
    if (apiPath === `/users/${PROJECT_USER.$id}`) return json(200, PROJECT_USER)
    if (apiPath === `/users/${PROJECT_USER.$id}/mfa/factors`)
      return json(200, {
        totp: false,
        phone: false,
        email: false,
        recoveryCode: false,
      })
    if (apiPath === `/users/${PROJECT_USER.$id}/sessions`)
      return json(200, { total: 0, sessions: [] })

    if (apiPath === '/account') return json(200, ACCOUNT)
    if (apiPath === '/account/prefs') {
      return request.method() === 'PATCH'
        ? json(200, { ...ACCOUNT, prefs: request.postDataJSON().prefs })
        : json(200, ACCOUNT.prefs)
    }
    if (apiPath === '/account/sessions')
      return json(200, { total: 0, sessions: [] })
    if (apiPath === '/health/version') return json(200, { version: '1.8.0' })
    if (apiPath === '/console/variables') return json(200, {})
    if (
      apiPath === '/console/scopes/project' ||
      apiPath === `/organizations/${ORGANIZATION.$id}/roles`
    )
      return json(200, { roles: OWNER_ROLES, scopes: OWNER_SCOPES })
    if (apiPath === '/organizations' || apiPath === '/teams')
      return json(200, { total: 1, teams: [ORGANIZATION] })
    if (
      apiPath === `/organizations/${ORGANIZATION.$id}` ||
      apiPath === `/teams/${ORGANIZATION.$id}`
    )
      return json(200, ORGANIZATION)
    if (apiPath.endsWith('/memberships'))
      return json(200, { total: 0, memberships: [] })
    if (apiPath === '/projects' || apiPath === '/organization/projects')
      return json(200, { total: 1, projects: [PROJECT] })
    if (
      apiPath === '/project' ||
      apiPath === `/projects/${PROJECT_ID}` ||
      apiPath === `/projects/${PROJECT_ID}/console-access`
    )
      return json(200, PROJECT)

    return json(404, {
      message: 'Not found',
      code: 404,
      type: 'general_route_not_found',
      version: '1.0',
    })
  })

  return mock
}

/** Cloud profile with analytics on (it is off until launch). */
async function useProfile(page: Page) {
  await page.addInitScript(() => {
    window.localStorage.setItem(
      'debug:consoleProfile',
      JSON.stringify({ id: 'cloud', features: { analytics: true } }),
    )
  })
}

async function openProperty(page: Page, path = '') {
  await page.goto(`/projects/${PROJECT_ID}/analytics/${PROPERTY_ID}${path}`, {
    waitUntil: 'domcontentloaded',
  })
}

/** The active filter chips row, under the overview controls. */
function filterChips(page: Page) {
  return page.getByText('Filtered by', { exact: true }).locator('xpath=..')
}

/** Card headings with an info hint read as "<title> More info". */
function cardHeading(page: Page, title: string) {
  return page.getByRole('heading', {
    name: new RegExp(`^${title}( More info)?$`),
  })
}

function card(page: Page, title: string) {
  return page
    .locator('div.rounded-lg')
    .filter({ has: cardHeading(page, title) })
}

/** Overview metric tabs; the interval toggle is pressable too, without an info hint. */
function overviewMetrics(page: Page) {
  return page
    .locator('[role="button"][aria-pressed]')
    .filter({ has: page.getByRole('button', { name: 'More info' }) })
}

async function attachScreenshot(page: Page, name: string) {
  await test.info().attach(name, {
    body: await page.screenshot({ animations: 'disabled', fullPage: true }),
    contentType: 'image/png',
  })
}

test.describe('analytics property (mocked API)', () => {
  test.beforeEach(async ({ page }) => {
    await page.setViewportSize({ width: 1440, height: 900 })
    await useProfile(page)
  })

  test('shows events, users, versions and event props', async ({ page }) => {
    const mock = await mockAppwriteApi(page, {
      identifyUsers: true,
      hasUsers: true,
    })
    await openProperty(page)

    await expect(page.getByText('4.3K').first()).toBeVisible({
      timeout: 30_000,
    })
    const usersMetric = page
      .locator('[role="button"][aria-pressed]')
      .filter({ has: page.getByText('Users', { exact: true }) })
    await expect(usersMetric).toContainText('37')

    // Project users read as people and link to Auth; other IDs stay IDs.
    const users = card(page, 'Users')
    await expect(users.getByText('Jane Cooper')).toBeVisible()
    await expect(users.getByText('user-b')).toBeVisible()
    await expect(users.getByRole('link')).toHaveCount(1)
    await expect(users.getByRole('link')).toHaveAttribute(
      'href',
      `/projects/${PROJECT_ID}/auth/users/user-a`,
    )

    const props = card(page, 'Event properties')
    await expect(props.getByRole('tab', { name: 'plan' })).toBeVisible()
    await expect(props.getByText('pro', { exact: true })).toBeVisible()
    await props.getByRole('tab', { name: 'source' }).click()
    await expect(props.getByText('ads', { exact: true })).toBeVisible()
    expect(
      mock.metrics.some((url) => url.searchParams.get('propKey') === 'source'),
    ).toBe(true)

    const technology = card(page, 'Technology')
    await technology.getByRole('button', { name: /Versions/ }).click()
    await page.getByRole('menuitem', { name: 'Browser versions' }).click()
    await expect(technology.getByText('141.0')).toBeVisible()
    await attachScreenshot(page, 'property-overview')

    // A prop value filters the series on props.<key>, never the flat aggregate.
    await props.getByRole('tab', { name: 'plan' }).click()
    const before = mock.metrics.length
    await props.getByText('pro', { exact: true }).click()
    await expect(page.getByText('Filtered by')).toBeVisible()
    // Per-bucket users don't sum to a range total, so none is shown.
    await expect(usersMetric).not.toContainText('37')
    await expect(usersMetric).toContainText('-')
    const carries = (url: URL) =>
      listParam(url, 'queries').some(
        (query) => query.includes('props.plan') && query.includes('pro'),
      )
    await expect
      .poll(() =>
        mock.metrics
          .slice(before)
          .some((url) => url.searchParams.get('interval') && carries(url)),
      )
      .toBe(true)
    expect(
      mock.metrics
        .slice(before)
        .some(
          (url) =>
            !url.searchParams.get('interval') &&
            listParam(url, 'dimensions').length === 0 &&
            carries(url),
        ),
    ).toBe(false)
    await attachScreenshot(page, 'property-prop-filter')
  })

  test('shows the signed-in share of visitors', async ({ page }) => {
    await mockAppwriteApi(page, { identifyUsers: true, hasUsers: true })
    await openProperty(page)

    const usersMetric = overviewMetrics(page).filter({
      has: page.getByText('Users', { exact: true }),
    })
    await expect(usersMetric).toContainText('37', { timeout: 30_000 })
    // 37 users over 120 visitors in the flat aggregate.
    await usersMetric.hover()
    await expect(page.getByRole('tooltip')).toContainText(
      '30.8% of visitors signed in',
    )
    await usersMetric.click()
    await expect(page.getByText('· 30.8% of visitors signed in')).toBeVisible()
  })

  test('opens a user from the Users card', async ({ page }) => {
    const mock = await mockAppwriteApi(page, {
      identifyUsers: true,
      hasUsers: true,
    })
    await openProperty(page)

    await card(page, 'Users')
      .getByText('Jane Cooper')
      .click({ timeout: 30_000 })
    await expect(page).toHaveURL(
      new RegExp(`/analytics/${PROPERTY_ID}/users/user-a$`),
    )

    const stats = page.locator('main')
    await expect(stats.getByText('Visits', { exact: true })).toBeVisible()
    for (const [label, value] of [
      ['Visits', '3'],
      ['Pageviews', '8'],
      ['Events', '13'],
    ]) {
      await expect(
        stats
          .locator('div')
          .filter({ has: page.getByText(label, { exact: true }) })
          .filter({ hasText: new RegExp(`^${label}${value}$`) }),
      ).toHaveCount(1)
    }
    await expect(stats.getByText('2 hours ago')).toBeVisible()

    const pages = card(page, 'Pages')
    await expect(pages.getByText(/^\/(docs|pricing)$/)).toHaveText([
      '/docs',
      '/pricing',
    ])
    const events = card(page, 'Custom events')
    await expect(events.getByText('signup')).toBeVisible()
    await expect(events.getByText('pageview')).toHaveCount(0)

    // userId is events-only, so the flat aggregate is never asked for it.
    const forUser = mock.metrics.filter((url) =>
      listParam(url, 'queries').some((query) => query.includes('userId')),
    )
    expect(forUser.length).toBeGreaterThan(0)
    expect(
      forUser.some(
        (url) =>
          !url.searchParams.get('interval') &&
          listParam(url, 'dimensions').length === 0,
      ),
    ).toBe(false)
    await attachScreenshot(page, 'property-user')

    // A value opens the property filtered by the user and that value.
    await pages.getByText('/docs').click()
    await expect(page).toHaveURL(new RegExp(`/analytics/${PROPERTY_ID}\\?`))
    await expect(page.getByText('Filtered by')).toBeVisible()
    await expect(page.locator('main')).toContainText('Jane Cooper')
    await expect(page.locator('main')).toContainText('/docs')
  })

  test('hides users when the property records none', async ({ page }) => {
    await mockAppwriteApi(page)
    await openProperty(page)

    await expect(page.getByText('4.3K').first()).toBeVisible({
      timeout: 30_000,
    })
    await expect(card(page, 'Event properties')).toBeVisible()
    await expect(cardHeading(page, 'Users')).toHaveCount(0)
  })

  test('shows users sent by a server with the setting off', async ({
    page,
  }) => {
    await mockAppwriteApi(page, { hasUsers: true })
    await openProperty(page)

    await expect(card(page, 'Users').getByText('Jane Cooper')).toBeVisible({
      timeout: 30_000,
    })
  })

  test('lists signed-in users in the live popover', async ({ page }) => {
    await mockAppwriteApi(page, { identifyUsers: true, hasUsers: true })
    await openProperty(page)

    const pill = page.getByRole('button', { name: 'Visitors online now' })
    await expect(pill).toContainText('120', { timeout: 30_000 })
    await pill.click()

    const popover = page.getByRole('dialog')
    await expect(popover.getByText('37 signed in')).toBeVisible()
    await expect(popover.getByText('Signed in now')).toBeVisible()
    await expect(
      popover.getByRole('link', { name: 'Jane Cooper' }),
    ).toHaveAttribute('href', `/projects/${PROJECT_ID}/auth/users/user-a`)
    // An ID with no project user is listed, without a link.
    await expect(popover.getByText('user-b')).toBeVisible()
    await expect(popover.getByRole('link', { name: 'user-b' })).toHaveCount(0)
    await expect(popover.getByText('and 35 more')).toBeVisible()
    await attachScreenshot(page, 'live-signed-in')
  })

  test('filters by a user and names them on the chip', async ({ page }) => {
    const mock = await mockAppwriteApi(page, {
      identifyUsers: true,
      hasUsers: true,
    })
    await openProperty(page)

    // A row opens the user's page; filtering is in the row's menu.
    const users = card(page, 'Users')
    await users
      .getByText('Jane Cooper')
      .click({ button: 'right', timeout: 30_000 })
    await page.getByRole('menuitem', { name: 'Filter by this value' }).click()

    const chips = filterChips(page)
    await expect(chips.getByText('Jane Cooper')).toBeVisible()
    await expect(chips.getByText('user-a')).toHaveCount(0)
    await expect
      .poll(() =>
        mock.metrics.some((url) =>
          listParam(url, 'queries').some(
            (query) => query.includes('userId') && query.includes('user-a'),
          ),
        ),
      )
      .toBe(true)
    await attachScreenshot(page, 'property-user-filter')
  })

  test('filters from a row in the Show more dialog', async ({ page }) => {
    const mock = await mockAppwriteApi(page, { manyPages: true })
    await openProperty(page)

    // The row's menu opens over the dialog, not behind it.
    await card(page, 'Pages')
      .getByRole('button', { name: 'Show more' })
      .click({ timeout: 30_000 })
    const dialog = page.getByRole('dialog')
    await dialog.getByText('/page-12').click({ button: 'right' })
    const filter = page.getByRole('menuitem', { name: 'Filter by this value' })
    await expect(filter).toBeVisible()
    await attachScreenshot(page, 'show-more-menu')
    await filter.click()

    await expect(filterChips(page).getByText('/page-12')).toBeVisible()
    await expect
      .poll(() =>
        mock.metrics.some((url) => filtersOn(url, 'page', '/page-12')),
      )
      .toBe(true)
  })

  test('uses app terms and leaves bounce rate off a mobile property', async ({
    page,
  }) => {
    await mockAppwriteApi(page, { type: AnalyticsPropertyType.Mobile })
    await openProperty(page)

    const metrics = overviewMetrics(page)
    await expect(metrics.first()).toContainText('Active users', {
      timeout: 30_000,
    })
    await expect(metrics).toHaveText([
      /^Active users/,
      /^Sessions/,
      /^Screen views/,
      /^Events/,
      /^Screens\/session/,
      /^Session length/,
      /^Engagement time/,
    ])
    await expect(
      page.locator('main').getByText('Mobile', { exact: true }).first(),
    ).toBeVisible()
    await expect(
      card(page, 'Locations').getByText('Where your users are'),
    ).toBeVisible()
    await attachScreenshot(page, 'property-mobile-app-terms')
  })

  test('opens a mobile property on humans only', async ({ page }) => {
    const mock = await mockAppwriteApi(page, {
      type: AnalyticsPropertyType.Mobile,
    })
    await openProperty(page)

    await expect(page.getByText(/^Humans\s*only$/)).toBeVisible({
      timeout: 30_000,
    })
    await expect
      .poll(() =>
        mock.metrics.some((url) => filtersOn(url, 'trafficType', 'human')),
      )
      .toBe(true)

    // Turning the default off is kept in the URL, so it survives a reload.
    await page
      .locator('button[aria-pressed="true"]')
      .filter({ hasText: 'Humans' })
      .click()
    await expect(page.getByText(/^Humans\s*only$/)).toHaveCount(0)
    await page.reload({ waitUntil: 'domcontentloaded' })
    await expect(card(page, 'Technology')).toBeVisible({ timeout: 30_000 })
    await expect(page.getByText(/^Humans\s*only$/)).toHaveCount(0)
  })

  test('opens a web property on all traffic', async ({ page }) => {
    await mockAppwriteApi(page)
    await openProperty(page)

    await expect(card(page, 'Technology')).toBeVisible({ timeout: 30_000 })
    await expect(page.getByText(/^Humans\s*only$/)).toHaveCount(0)
  })

  test('shows platforms and versions on a mobile Technology card', async ({
    page,
  }) => {
    const mock = await mockAppwriteApi(page, {
      type: AnalyticsPropertyType.Mobile,
    })
    await openProperty(page)

    const technology = card(page, 'Technology')
    await expect(technology.getByText('What your users are on')).toBeVisible({
      timeout: 30_000,
    })
    // Apps send no user agent, so there are no browser tabs.
    await expect(technology.getByRole('tab')).toHaveText([
      'Platforms',
      'Operating systems',
      'Devices',
      'Screen sizes',
    ])
    await expect(technology.getByText(/^(iOS|Android)$/)).toHaveText([
      'iOS',
      'Android',
    ])
    await technology.getByText('iOS', { exact: true }).click()
    await expect
      .poll(() => mock.metrics.some((url) => filtersOn(url, 'hostname', 'ios')))
      .toBe(true)

    await technology.getByRole('button', { name: /Versions/ }).click()
    await expect(page.getByRole('menuitem')).toHaveText([
      'OS versions',
      'App versions',
    ])
    await page.getByRole('menuitem', { name: 'App versions' }).click()
    await technology.getByText('1.2.0', { exact: true }).click()
    await expect
      .poll(() =>
        mock.metrics.some((url) => filtersOn(url, 'props.appVersion', '1.2.0')),
      )
      .toBe(true)
  })

  test('lists releases newest first with their stage and adoption', async ({
    page,
  }) => {
    await mockAppwriteApi(page, { type: AnalyticsPropertyType.Mobile })
    await openProperty(page)
    await page.getByRole('tab', { name: 'Releases' }).click({ timeout: 30_000 })
    await expect(page).toHaveURL(/\/releases/)

    const releases = card(page, 'Releases')
    await expect(releases.locator('tbody tr')).toHaveCount(2, {
      timeout: 30_000,
    })
    // The API ranks 1.1.0 first by users; the table orders by first seen.
    await expect(releases.locator('tbody tr td:first-child')).toHaveText([
      '1.2.0',
      '1.1.0',
    ])
    // 8 of 120 active users: the newest is still rolling out.
    await expect(releases.locator('tbody tr td:nth-child(2)')).toHaveText([
      'Rolling out',
      'Superseded',
    ])
    await expect(page.getByTestId('release-summary')).toContainText(
      /^1\.2\.0 reached 7% of active users in \d+ days\./,
    )
    await expect(page.getByTestId('version-adoption')).toBeVisible()
    await expect(releases.locator('[data-regression]')).toHaveCount(0)
    await attachScreenshot(page, 'property-mobile-releases')

    // The version menu belongs to the Overview.
    await expect(page.getByRole('button', { name: 'App version' })).toHaveCount(
      0,
    )
    await page.getByRole('tab', { name: 'Overview' }).click()
    await page.getByRole('button', { name: 'App version' }).click()
    await expect(page.getByRole('menuitemradio')).toHaveText([
      'All versions',
      '1.2.0',
      '1.1.0',
    ])
  })

  test('flags low adoption only on a release that stayed the newest for days', async ({
    page,
  }) => {
    const daysAgo = (days: number) =>
      new Date(Date.now() - days * DAY_MS).toISOString()
    await mockAppwriteApi(page, {
      type: AnalyticsPropertyType.Mobile,
      appVersions: {
        // 1.0.1 was replaced within hours; 1.1.0 was the newest for a week.
        window: [
          version('1.0.0', 100, LONG_AGO),
          version('1.2.0', 8, RECENT_RELEASE),
          version('1.1.0', 3, daysAgo(10)),
          version('1.0.1', 2, daysAgo(10.25)),
        ],
      },
    })
    await openProperty(page, '/releases')

    const releases = card(page, 'Releases')
    await expect(releases.locator('tbody tr td:first-child')).toHaveText(
      ['1.2.0', '1.1.0', '1.0.1', '1.0.0'],
      { timeout: 30_000 },
    )
    await expect(releases.locator('tbody tr td:nth-child(2)')).toHaveText([
      'Rolling out',
      'Low adoption',
      'Superseded',
      'Superseded',
    ])
  })

  test('lists releases a page at a time', async ({ page }) => {
    // 13 releases, one a day, newest yesterday.
    const daily = Array.from({ length: 13 }, (_, index) =>
      version(
        `1.${index}.0`,
        5 + index,
        new Date(Date.now() - (13 - index) * DAY_MS).toISOString(),
      ),
    )
    await mockAppwriteApi(page, {
      type: AnalyticsPropertyType.Mobile,
      appVersions: { window: daily },
    })
    await openProperty(page, '/releases')

    const releases = card(page, 'Releases')
    const rows = releases.locator('tbody tr')
    await expect(rows).toHaveCount(10, { timeout: 30_000 })
    await expect(rows.first()).toContainText('1.12.0')
    await expect(releases.getByText('10 of 13 releases')).toBeVisible()

    await releases.getByRole('button', { name: 'Show more' }).click()
    await expect(rows).toHaveCount(13)
    await expect(
      releases.getByRole('button', { name: 'Show more' }),
    ).toHaveCount(0)

    await releases.getByRole('button', { name: 'Show less' }).click()
    await expect(rows).toHaveCount(10)
  })

  test('marks a release on the UTC day the series counts it in', async ({
    browser,
  }) => {
    // West of UTC, 02:00 UTC is the evening before on the viewer's clock.
    const context = await browser.newContext({
      baseURL: test.info().project.use.baseURL,
      timezoneId: 'America/Los_Angeles',
      viewport: { width: 1440, height: 900 },
    })
    const page = await context.newPage()
    await useProfile(page)
    await mockAppwriteApi(page, { type: AnalyticsPropertyType.Mobile })
    await openProperty(page)

    await expect(
      page.getByRole('button', { name: 'Release 1.2.0' }),
    ).toHaveAttribute('data-release-day', RECENT_RELEASE.slice(0, 10), {
      timeout: 30_000,
    })
    await context.close()
  })

  test('filters to a version from its label, and hides the releases', async ({
    page,
  }) => {
    const mock = await mockAppwriteApi(page, {
      type: AnalyticsPropertyType.Mobile,
    })
    await openProperty(page)

    const label = page.getByRole('button', { name: 'Release 1.2.0' })
    await expect(label).toHaveText('1.2.0', { timeout: 30_000 })
    await label.click()
    await page.getByRole('button', { name: /^1\.2\.0/ }).click()
    await expect(page.getByRole('button', { name: 'App version' })).toHaveText(
      /1\.2\.0/,
    )
    await expect
      .poll(() =>
        mock.metrics.some((url) => filtersOn(url, 'props.appVersion', '1.2.0')),
      )
      .toBe(true)

    const legend = page.getByRole('button', { name: 'Releases', exact: true })
    await expect(legend).toHaveAttribute('aria-pressed', 'true')
    await legend.click()
    await expect(legend).toHaveAttribute('aria-pressed', 'false')
    await expect(page.locator('[data-release-day]')).toHaveCount(0)
  })

  test('keeps the API order when releases have no first-seen date', async ({
    page,
  }) => {
    await mockAppwriteApi(page, {
      type: AnalyticsPropertyType.Mobile,
      appVersions: {
        window: [version('1.1.0', 50, null), version('1.2.0', 8, null)],
      },
    })
    await openProperty(page, '/releases')

    const releases = card(page, 'Releases')
    await expect(releases.locator('tbody tr td:first-child')).toHaveText(
      ['1.1.0', '1.2.0'],
      { timeout: 30_000 },
    )
    await expect(
      releases.getByText(
        'Order unknown: some versions have no first-seen date',
      ),
    ).toBeVisible()
    // No order, so no newest release, stage or release before.
    await expect(releases.locator('tbody tr td:nth-child(2)')).toHaveText([
      '–',
      '–',
    ])
    await expect(page.getByTestId('release-summary')).toHaveCount(0)

    // Nor a place on the Overview chart.
    await page.getByRole('tab', { name: 'Overview' }).click()
    await expect(page.locator('.recharts-responsive-container')).toBeVisible({
      timeout: 30_000,
    })
    await expect(page.locator('[data-release-day]')).toHaveCount(0)
  })

  test('flags a ratio worse than the release before', async ({ page }) => {
    await mockAppwriteApi(page, {
      type: AnalyticsPropertyType.Mobile,
      appVersions: {
        // 1 event per session against 3 for the release before.
        window: [
          version('1.1.0', 50, LONG_AGO),
          { ...version('1.2.0', 8, RECENT_RELEASE), events: 8 },
        ],
      },
    })
    await openProperty(page, '/releases')

    const releases = card(page, 'Releases')
    const newest = releases.locator('tbody tr', { hasText: '1.2.0' })
    await expect(newest.locator('[data-regression]')).toHaveText('1.0', {
      timeout: 30_000,
    })
    await expect(releases.locator('[data-regression]')).toHaveCount(1)
    await expect(page.getByTestId('release-summary')).toContainText(
      'Events per session went from 3.0 to 1.0 compared with 1.1.0.',
    )
  })

  test('compares versions first seen in the same second with the one before', async ({
    page,
  }) => {
    // 10 events per session before them; 3 each for the tied pair.
    const before = { ...version('1.0.0', 5, LONG_AGO), events: 50 }
    const tiedA = version('1.1.0', 30, RECENT_RELEASE)
    const tiedB = version('1.2.0', 20, RECENT_RELEASE)
    await mockAppwriteApi(page, {
      type: AnalyticsPropertyType.Mobile,
      appVersions: { window: [tiedA, tiedB, before] },
    })
    await openProperty(page, '/releases')

    const releases = card(page, 'Releases')
    for (const tied of ['1.1.0', '1.2.0']) {
      await expect(
        releases
          .locator('tbody tr', { hasText: tied })
          .locator('[data-regression]'),
      ).toHaveCount(1, { timeout: 30_000 })
    }
  })

  test('flags nothing when the versions before tie', async ({ page }) => {
    await mockAppwriteApi(page, {
      type: AnalyticsPropertyType.Mobile,
      appVersions: {
        window: [
          version('1.0.0', 30, LONG_AGO),
          version('1.1.0', 20, LONG_AGO),
          { ...version('1.2.0', 5, RECENT_RELEASE), events: 5 },
        ],
      },
    })
    await openProperty(page, '/releases')

    const releases = card(page, 'Releases')
    await expect(page.getByTestId('release-summary')).toContainText(
      /^1\.2\.0 reached/,
      { timeout: 30_000 },
    )
    await expect(page.getByTestId('release-summary')).not.toContainText(
      'compared with',
    )
    await expect(releases.locator('[data-regression]')).toHaveCount(0)
  })

  test('flags nothing when an undated version could fall between', async ({
    page,
  }) => {
    await mockAppwriteApi(page, {
      type: AnalyticsPropertyType.Mobile,
      appVersions: {
        window: [
          version('1.0.0', 30, LONG_AGO),
          version('1.1.0', 20, null),
          { ...version('1.2.0', 5, RECENT_RELEASE), events: 5 },
        ],
      },
    })
    await openProperty(page, '/releases')

    const releases = card(page, 'Releases')
    await expect(
      releases.getByText(
        'Order unknown: some versions have no first-seen date',
      ),
    ).toBeVisible({ timeout: 30_000 })
    await expect(releases.locator('[data-regression]')).toHaveCount(0)
  })

  test('flags nothing when the release before has no traffic in the range', async ({
    page,
  }) => {
    await mockAppwriteApi(page, {
      type: AnalyticsPropertyType.Mobile,
      appVersions: {
        window: [{ ...version('1.2.0', 8, RECENT_RELEASE), events: 8 }],
        history: [
          version('1.1.0', 50, LONG_AGO),
          version('1.2.0', 8, RECENT_RELEASE),
        ],
      },
    })
    await openProperty(page, '/releases')

    const releases = card(page, 'Releases')
    await expect(releases.locator('tbody tr')).toHaveCount(1, {
      timeout: 30_000,
    })
    await expect(releases.locator('[data-regression]')).toHaveCount(0)
  })

  test('keeps goal conversions per goal under a version filter', async ({
    page,
  }) => {
    const mock = await mockAppwriteApi(page, {
      type: AnalyticsPropertyType.Mobile,
      goals: true,
    })
    await openProperty(page, `?goal=${SIGNUP_GOAL.$id}`)

    const goals = card(page, 'Goals')
    await expect(goals.getByText('Signed up')).toBeVisible({ timeout: 30_000 })
    await expect(page.getByText('Conversion rate 10.0%')).toBeVisible()

    await page.getByRole('button', { name: 'App version' }).click()
    await page.getByRole('menuitemradio', { name: '1.2.0' }).click()
    await expect
      .poll(() =>
        mock.metrics.some(
          (url) =>
            listParam(url, 'dimensions')[0] === 'goal' &&
            filtersOn(url, 'props.appVersion', '1.2.0'),
        ),
      )
      .toBe(true)
    await expect(goals.getByText('Signed up')).toBeVisible()
    // The flat totals read the sessions table, which has no app version.
    await expect(page.getByText('Not available with this filter')).toBeVisible()
    expect(
      mock.metrics.some(
        (url) =>
          url.searchParams.get('goalId') !== null &&
          listParam(url, 'dimensions').length === 0 &&
          filtersOn(url, 'props.appVersion', '1.2.0'),
      ),
    ).toBe(false)
  })

  test('reads release history on humans only and the table with every filter', async ({
    page,
  }) => {
    const mock = await mockAppwriteApi(page, {
      type: AnalyticsPropertyType.Mobile,
      appVersions: {
        // A narrower window can see a version later than it first appeared.
        window: [version('1.1.0', 50, NOW), version('1.2.0', 8, NOW)],
        history: APP_VERSIONS,
      },
    })
    await openProperty(page)

    await card(page, 'Technology')
      .getByText('iOS', { exact: true })
      .click({ timeout: 30_000 })
    await page.getByRole('button', { name: 'App version' }).click()
    await page.getByRole('menuitemradio', { name: '1.2.0' }).click()
    // The tab keeps the filters.
    await page.getByRole('tab', { name: 'Releases' }).click()
    await expect(page).toHaveURL(/\/releases\?query=/)

    const attributes = (url: URL) =>
      listParam(url, 'queries').map((query) => JSON.parse(query).attribute)
    const releaseReads = () =>
      mock.metrics.filter(
        (url) => url.searchParams.get('propKey') === 'appVersion',
      )
    const isHistory = (url: URL) =>
      url.searchParams.get('startAt') === PROPERTY_CREATED_AT
    await expect
      .poll(() =>
        releaseReads().some(
          (url) => !isHistory(url) && filtersOn(url, 'hostname', 'ios'),
        ),
      )
      .toBe(true)
    const history = releaseReads().filter(isHistory)
    expect(history.length).toBeGreaterThan(0)
    for (const url of history) {
      expect(filtersOn(url, 'trafficType', 'human')).toBe(true)
      expect(attributes(url)).not.toContain('hostname')
      expect(attributes(url)).not.toContain('props.appVersion')
    }

    // First seen comes from the history, not the window.
    const firstSeen = new Date(RECENT_RELEASE).toLocaleDateString('en-US', {
      month: 'short',
      day: 'numeric',
      year: 'numeric',
    })
    await expect(
      card(page, 'Releases').locator('tbody tr', { hasText: '1.2.0' }),
    ).toContainText(firstSeen)
  })

  test("opens the Overview on a row's version, and keeps it on the way back", async ({
    page,
  }) => {
    const mock = await mockAppwriteApi(page, {
      type: AnalyticsPropertyType.Mobile,
    })
    await openProperty(page, '/releases')

    const releases = card(page, 'Releases')
    const selected = releases.locator('tr[aria-selected="true"] td:first-child')
    await expect(releases.locator('tbody tr')).toHaveCount(2, {
      timeout: 30_000,
    })
    await expect(selected).toHaveCount(0)

    await releases.locator('tbody tr', { hasText: '1.1.0' }).click()
    await expect(page).not.toHaveURL(/\/releases/)
    await expect(page.getByRole('tab', { name: 'Overview' })).toHaveAttribute(
      'aria-selected',
      'true',
    )
    await expect(page.getByRole('button', { name: 'App version' })).toHaveText(
      /1\.1\.0/,
      { timeout: 30_000 },
    )
    await expect
      .poll(() =>
        mock.metrics.some((url) => filtersOn(url, 'props.appVersion', '1.1.0')),
      )
      .toBe(true)

    // Back on Releases, every version is listed and the filtered one is marked.
    await page.getByRole('tab', { name: 'Releases' }).click()
    await expect(selected).toHaveText('1.1.0', { timeout: 30_000 })
    await expect(releases.locator('tbody tr')).toHaveCount(2)
  })

  test('has no Releases tab on a website', async ({ page }) => {
    await mockAppwriteApi(page)
    await openProperty(page, '/releases')

    // A website has no versions: its Releases URL opens the Overview.
    await expect(page).not.toHaveURL(/\/releases/, { timeout: 30_000 })
    await expect(page.getByRole('tab', { name: 'Overview' })).toHaveAttribute(
      'aria-selected',
      'true',
    )
    await expect(page.getByRole('tab', { name: 'Releases' })).toHaveCount(0)
  })

  test('names entry screens of sessions that never reported one', async ({
    page,
  }) => {
    await mockAppwriteApi(page, { type: AnalyticsPropertyType.Mobile })
    await openProperty(page)

    const screens = card(page, 'Screens')
    await expect(screens).toBeVisible({ timeout: 30_000 })
    await screens.getByRole('tab', { name: 'Entry screens' }).click()
    await expect(screens.getByText('/home', { exact: true })).toBeVisible()
    await expect(
      screens.getByText('No screen (resumed)', { exact: true }),
    ).toBeVisible()
  })

  test('closes a mobile property with its custom events, as on web', async ({
    page,
  }) => {
    await mockAppwriteApi(page, { type: AnalyticsPropertyType.Mobile })
    await openProperty(page)

    const events = card(page, 'Custom events')
    const installs = card(page, 'Installs')
    const screens = card(page, 'Screens')
    await expect(installs).toBeVisible({ timeout: 30_000 })
    await expect(screens).toBeVisible()
    const [eventsBox, installsBox, screensBox] = await Promise.all([
      events.boundingBox(),
      installs.boundingBox(),
      screens.boundingBox(),
    ])
    expect(eventsBox!.y).toBeGreaterThan(installsBox!.y)
    expect(eventsBox!.y).toBeGreaterThan(screensBox!.y)
  })

  test('splits installs from push notifications on a mobile property', async ({
    page,
  }) => {
    await mockAppwriteApi(page, {
      type: AnalyticsPropertyType.Mobile,
      mobileEvents: true,
    })
    await openProperty(page)

    const installs = card(page, 'Installs')
    await expect(installs).toContainText('1.2K', { timeout: 30_000 })
    await expect(installs).toContainText('300')
    await expect(installs).not.toContainText('Push')

    // Received, opened and the rate between them.
    const push = card(page, 'Push notifications')
    await expect(push).toContainText('5.0K')
    await expect(push).toContainText('640')
    await expect(push).toContainText('12.8%')
    // Newest first: Messaging messages read as their title and link to it,
    // and pushes from other senders, with no send time, follow.
    const sale = push.getByRole('link', { name: /Black Friday sale/ })
    await expect(sale).toHaveAttribute(
      'href',
      `/projects/${PROJECT_ID}/messaging/msg-sale`,
    )
    await expect(sale).toContainText('2.4K delivered')
    // The row's own Opened over Received (500 of 2.0K), like the card's
    // total, not of the 2.4K Messaging delivered.
    await expect(sale).toContainText('25.0%')
    await expect(sale).not.toContainText('20.8%')
    await expect(push.getByText('msg-launch')).toBeVisible()
    await expect(push.getByText(/^(Black Friday sale|msg-launch)$/)).toHaveText(
      ['Black Friday sale', 'msg-launch'],
    )
    await push.scrollIntoViewIfNeeded()
    await attachScreenshot(page, 'property-mobile-installs-push')
  })

  test('lists push messages newest first, inside the card', async ({
    page,
  }) => {
    await mockAppwriteApi(page, {
      type: AnalyticsPropertyType.Mobile,
      mobileEvents: true,
      pushMessages: true,
    })
    await openProperty(page)

    const push = card(page, 'Push notifications')
    const rows = push.locator('a[href*="/messaging/"]')
    await expect(rows).toHaveCount(3, { timeout: 30_000 })
    await expect(rows.locator('span[title]')).toHaveText([
      'Price drop',
      'Weekly digest',
      'Spring launch',
    ])
    await expect(rows.first()).toContainText('1 hour ago')

    // Four opens on three receipts: every open proves a receipt, so the rate
    // stops at 100%, and it ignores the 36 Messaging delivered.
    const spring = rows.nth(2)
    await expect(spring).toContainText('36 delivered')
    await expect(spring).toContainText('100.0%')
    await expect(spring).not.toContainText('11.1%')
    await expect(push).not.toContainText('133')

    // The rows and "Show more" stay inside the card.
    await push.scrollIntoViewIfNeeded()
    const showMore = push.getByRole('button', { name: 'Show more' })
    await expect(showMore).toBeVisible()
    const cardBox = (await push.boundingBox())!
    const showMoreBox = (await showMore.boundingBox())!
    expect(showMoreBox.y + showMoreBox.height).toBeLessThanOrEqual(
      cardBox.y + cardBox.height,
    )
    await attachScreenshot(page, 'property-mobile-push-messages')

    // Most opened first, remembered with the card's other settings.
    await push.getByRole('radio', { name: 'Most opened' }).click()
    await expect(rows.locator('span[title]')).toHaveText([
      'Spring launch',
      'Security update',
      'Weekly digest',
    ])
  })

  test('expands every push message in a dialog', async ({ page }) => {
    await mockAppwriteApi(page, {
      type: AnalyticsPropertyType.Mobile,
      mobileEvents: true,
      pushMessages: true,
    })
    await openProperty(page)

    const push = card(page, 'Push notifications')
    await push
      .getByRole('button', { name: 'Show more' })
      .click({ timeout: 30_000 })

    const dialog = page.getByRole('dialog')
    const rows = dialog.locator('a[href*="/messaging/"]')
    await expect(rows.locator('span[title]')).toHaveText([
      'Price drop',
      'Weekly digest',
      'Spring launch',
      'Security update',
      'Order shipped',
      'type, scope, version, +1',
    ])
    await expect(dialog).toContainText('6 messages')
    // Data-only pushes read as their data, never their ID, and say so.
    await expect(rows.nth(4)).toContainText('Data only')
    await expect(rows.nth(5)).toContainText('Data only')
    await expect(rows.first()).not.toContainText('Data only')
    await expect(dialog).not.toContainText('msg-shipped')
    await expect(dialog).not.toContainText('msg-sync')
    await attachScreenshot(page, 'property-mobile-push-dialog')

    // The card's sort, from inside the dialog.
    await dialog.getByRole('radio', { name: 'Most opened' }).click()
    await expect(rows.first()).toContainText('Spring launch')
    await expect(rows.last()).toContainText('type, scope, version, +1')

    // Filter by title, and by the title a data-only push carries.
    const filter = dialog.getByPlaceholder('Filter messages...')
    await filter.fill('digest')
    await expect(rows.locator('span[title]')).toHaveText(['Weekly digest'])
    await expect(dialog).toContainText('1 message')
    await filter.fill('shipped')
    await expect(rows.locator('span[title]')).toHaveText(['Order shipped'])
  })

  test('asks for the tracking SDK before the first install', async ({
    page,
  }) => {
    await mockAppwriteApi(page, { type: AnalyticsPropertyType.Mobile })
    await openProperty(page)

    const installs = card(page, 'Installs')
    await expect(installs.getByText('No installs tracked yet')).toBeVisible({
      timeout: 30_000,
    })
    await expect(
      installs.getByRole('button', { name: 'Add the tracking SDK' }),
    ).toBeVisible()
    const push = card(page, 'Push notifications')
    await expect(
      push.getByText('No push notifications tracked yet'),
    ).toBeVisible()
    await expect(
      push.getByRole('link', { name: 'Open Messaging' }),
    ).toBeVisible()
  })

  test('leads with events on an agent property', async ({ page }) => {
    await mockAppwriteApi(page, { type: AnalyticsPropertyType.Agent })
    await openProperty(page)

    const metrics = overviewMetrics(page)
    await expect(metrics.first()).toContainText('Events', { timeout: 30_000 })
    await expect(metrics.first()).toHaveAttribute('aria-pressed', 'true')
    await expect(metrics).toHaveText([/^Events/, /^Visits/, /^Visit duration/])
    await attachScreenshot(page, 'property-agent-metrics')
  })

  test('ranks agent models by calls', async ({ page }) => {
    await mockAppwriteApi(page, {
      type: AnalyticsPropertyType.Agent,
      agentProps: true,
    })
    await openProperty(page)

    const models = card(page, 'Models and tools')
    await expect(models).toBeVisible({ timeout: 30_000 })
    // Only keys that arrived get a tab, and a single tab shows no tab bar.
    await expect(models.getByRole('tab')).toHaveCount(0)
    await expect(models.getByText(/^(gpt-5|claude-sonnet-5-5)$/)).toHaveText([
      'claude-sonnet-5-5',
      'gpt-5',
    ])
    await expect(models).toContainText('900')
    await attachScreenshot(page, 'property-agent-models')
  })

  test('hides models and tools without agent props', async ({ page }) => {
    await mockAppwriteApi(page, { type: AnalyticsPropertyType.Agent })
    await openProperty(page)

    await expect(card(page, 'Event properties')).toBeVisible({
      timeout: 30_000,
    })
    await expect(cardHeading(page, 'Models and tools')).toHaveCount(0)
  })

  test('adds, edits and deletes a chart note', async ({ page }) => {
    const mock = await mockAppwriteApi(page)
    await openProperty(page)

    await page.getByRole('button', { name: 'Add note' }).click({
      timeout: 30_000,
    })
    const dialog = page.getByRole('dialog')
    await dialog.getByLabel('Note text').fill('Launched pricing page')
    await dialog.getByRole('button', { name: 'Add', exact: true }).click()
    await expect(page.getByText('Note added')).toBeVisible()
    expect(mock.annotations.map((note) => note.content)).toEqual([
      'Launched pricing page',
    ])

    await page.getByRole('button', { name: 'Show notes' }).click()
    const popover = page.locator('[data-slot="popover-content"]')
    await expect(popover).toContainText('Launched pricing page')
    await expect(popover).toContainText('You')
    await attachScreenshot(page, 'property-chart-note')

    await popover.getByRole('button', { name: 'Edit note' }).click()
    await dialog.getByLabel('Note text').fill('Launched the pricing page')
    await dialog.getByRole('button', { name: 'Update' }).click()
    await expect(page.getByText('Note updated')).toBeVisible()
    expect(mock.annotations[0].content).toBe('Launched the pricing page')

    await page.getByRole('button', { name: 'Show notes' }).click()
    await popover.getByRole('button', { name: 'Delete note' }).click()
    await page.getByRole('button', { name: 'Delete', exact: true }).click()
    await expect(page.getByText('Note deleted')).toBeVisible()
    expect(mock.annotations).toEqual([])
    await expect(page.getByRole('button', { name: 'Show notes' })).toHaveCount(
      0,
    )
  })

  test('edits and deletes from a note popover without adding a note', async ({
    page,
  }) => {
    const mock = await mockAppwriteApi(page)
    await openProperty(page)

    await page.getByRole('button', { name: 'Add note' }).click({
      timeout: 30_000,
    })
    const dialog = page.getByRole('dialog')
    await dialog.getByLabel('Note text').fill('Launched pricing page')
    await dialog.getByRole('button', { name: 'Add', exact: true }).click()
    await expect(page.getByText('Note added')).toBeVisible()
    await expect(dialog).toHaveCount(0)

    const popover = page.locator('[data-slot="popover-content"]')
    await page.getByRole('button', { name: 'Show notes' }).click()
    await popover.getByRole('button', { name: 'Edit note' }).click()
    await expect(dialog).toHaveCount(1)
    await expect(dialog).toContainText('Edit note')
    await dialog.getByRole('button', { name: 'Cancel' }).click()
    await expect(dialog).toHaveCount(0)

    await page.getByRole('button', { name: 'Show notes' }).click()
    await popover.getByRole('button', { name: 'Delete note' }).click()
    await expect(dialog).toHaveCount(1)
    await expect(dialog).toContainText('Delete note')
    await dialog.getByRole('button', { name: 'Delete', exact: true }).click()
    await expect(page.getByText('Note deleted')).toBeVisible()
    expect(mock.annotations).toEqual([])
    await expect(dialog).toHaveCount(0)
  })

  test('says when older days show daily totals', async ({ page }) => {
    await mockAppwriteApi(page, { seriesHistory: { summarized: true } })
    await openProperty(page)

    await expect(
      page.getByText('Days older than 180 days show daily totals'),
    ).toBeVisible({ timeout: 30_000 })
    await attachScreenshot(page, 'property-history-summarized')
  })

  test('says when a view stops at the last 180 days', async ({ page }) => {
    await mockAppwriteApi(page, {
      seriesHistory: { summarized: true, summarizedExcluded: true },
    })
    await openProperty(page)

    const notice = page.getByTestId('analytics-history-notice')
    await expect(notice).toHaveText('This view covers the last 180 days only', {
      timeout: 30_000,
    })
    await expect(notice).toHaveAttribute(
      'title',
      'Hourly charts and some filters need event detail, which is kept for 180 days.',
    )
    await attachScreenshot(page, 'property-history-excluded')
  })

  test('says when imported data is left out', async ({ page }) => {
    await mockAppwriteApi(page, { seriesHistory: { importedExcluded: true } })
    await openProperty(page)

    const notice = page.getByTestId('analytics-history-notice')
    await expect(notice).toHaveText(
      "Imported data isn't included with these filters",
      { timeout: 30_000 },
    )

    // Hourly buckets need a range of 31 days or less.
    await page
      .getByRole('button', { name: /^Last / })
      .first()
      .click()
    await page.getByText('Last 7 days', { exact: true }).last().click()
    await page.getByRole('radio', { name: '1h', exact: true }).click()
    await expect(notice).toHaveText('Imported data is only available by day')
  })

  test('starts All time at imported history', async ({ page }) => {
    const importedSince = new Date(Date.now() - 700 * DAY_MS)
    const mock = await mockAppwriteApi(page, {
      importedSince: importedSince.toISOString(),
    })
    await openProperty(page)

    await page
      .getByRole('button', { name: /^Last / })
      .first()
      .click({ timeout: 30_000 })
    await page.getByText('All time', { exact: true }).click()

    await expect
      .poll(() =>
        mock.metrics.some((url) => {
          const startAt = url.searchParams.get('startAt')
          return (
            !!url.searchParams.get('interval') &&
            Math.abs(
              new Date(startAt ?? 0).getTime() - importedSince.getTime(),
            ) <= DAY_MS
          )
        }),
      )
      .toBe(true)
  })

  test('says when only the comparison shows daily totals', async ({ page }) => {
    await mockAppwriteApi(page, {
      seriesHistory: { summarized: true },
      seriesHistoryOnComparisonOnly: true,
    })
    await openProperty(page)

    const notice = page.getByTestId('analytics-history-notice')
    await expect(notice).toHaveText(
      'Days older than 180 days show daily totals',
      { timeout: 30_000 },
    )

    await page.getByRole('button', { name: 'Compare', exact: true }).click()
    await page.getByRole('menuitemradio', { name: 'No comparison' }).click()
    await expect(notice).toHaveCount(0)
  })

  test('shows a note in the chart tooltip and offers to add one', async ({
    page,
  }) => {
    const mock = await mockAppwriteApi(page)
    mock.annotations.push({
      $id: 'note1',
      $createdAt: NOW,
      $updatedAt: NOW,
      propertyId: PROPERTY_ID,
      userId: ACCOUNT.$id,
      date: new Date(Date.now() - 4 * 24 * 60 * 60 * 1000).toISOString(),
      content: 'Launched pricing page',
    })
    await openProperty(page)

    const chart = page.getByLabel('Drag on the chart to select a date range')
    await page
      .getByRole('button', { name: 'Show notes' })
      .hover({ timeout: 30_000 })
    const tooltip = chart.locator('.recharts-tooltip-wrapper')
    await expect(tooltip).toContainText('Launched pricing page')
    await expect(page.getByText('Notes', { exact: true })).toBeVisible()

    // A bucket without notes offers one where its badge will go.
    const box = (await chart.boundingBox())!
    await page.mouse.move(box.x + box.width * 0.4, box.y + box.height / 2)
    await expect(chart.getByText('Add note')).toBeVisible()
    const chip = chart.locator('[data-annotation-add]')
    const chipBox = (await chip.boundingBox())!
    await page.mouse.move(
      chipBox.x + chipBox.width / 2,
      chipBox.y + chipBox.height / 2,
    )
    // Whatever sits under the chip must show the pointer.
    const cursorUnderChip = await page.evaluate(
      ({ x, y }) => {
        const el = document.elementFromPoint(x, y)
        return el ? getComputedStyle(el).cursor : null
      },
      { x: chipBox.x + chipBox.width / 2, y: chipBox.y + chipBox.height / 2 },
    )
    expect(cursorUnderChip).toBe('pointer')
    await chart.click({ position: { x: box.width * 0.4, y: box.height / 2 } })
    await expect(page.getByRole('dialog')).toContainText('Add note')
    await page.keyboard.press('Escape')
    await expect(page.getByRole('dialog')).toBeHidden()

    // A day with notes adds another from its popover.
    await page.getByRole('button', { name: 'Show notes' }).click()
    await page
      .getByRole('dialog')
      .getByRole('button', { name: 'Add note' })
      .click()
    await expect(page.getByLabel('Note text')).toBeVisible()
  })

  test('wraps a long unbroken note', async ({ page }) => {
    await mockAppwriteApi(page)
    await openProperty(page)

    await page.getByRole('button', { name: 'Add note' }).click({
      timeout: 30_000,
    })
    const dialog = page.getByRole('dialog')
    await dialog.getByLabel('Note text').fill('a'.repeat(600))
    await expect(dialog.getByText('512/512')).toBeVisible()
    const viewport = page.viewportSize()!
    const box = await dialog.boundingBox()
    expect(box!.x + box!.width).toBeLessThanOrEqual(viewport.width)
    await expect(
      dialog.getByRole('button', { name: 'Add', exact: true }),
    ).toBeInViewport({ ratio: 1 })
    await dialog.getByRole('button', { name: 'Add', exact: true }).click()
    await expect(page.getByText('Note added')).toBeVisible()

    await page.getByRole('button', { name: 'Show notes' }).click()
    const popover = page.locator('[data-slot="popover-content"]')
    await expect(popover.getByText('a'.repeat(512))).toBeVisible()
    const popoverBox = await popover.boundingBox()
    const textBox = await popover.getByText('a'.repeat(512)).boundingBox()
    expect(textBox!.x + textBox!.width).toBeLessThanOrEqual(
      popoverBox!.x + popoverBox!.width,
    )
  })

  test('zooms on a drag without adding a note', async ({ page }) => {
    const mock = await mockAppwriteApi(page)
    await openProperty(page)

    const chart = page.getByLabel('Drag on the chart to select a date range')
    const box = await chart.boundingBox({ timeout: 30_000 })
    if (!box) throw new Error('Chart has no box')
    const seriesStarts = () =>
      mock.metrics
        .filter((url) => url.searchParams.get('interval'))
        .map((url) => url.searchParams.get('startAt') ?? '')
    await expect.poll(() => seriesStarts().length).toBeGreaterThan(0)
    const initialStart = seriesStarts().sort().at(-1)!
    const y = box.y + box.height / 2
    await page.mouse.move(box.x + box.width * 0.3, y)
    // The brush anchors on the hovered bucket, so wait for the hover to land.
    await expect(chart.locator('.recharts-tooltip-wrapper')).toBeVisible()
    await page.mouse.down()
    await page.mouse.move(box.x + box.width * 0.6, y, { steps: 5 })
    await page.mouse.up()

    // The zoomed range starts after the initial one, so the brush committed.
    await expect
      .poll(() => seriesStarts().some((start) => start > initialStart))
      .toBe(true)
    await expect(page.getByRole('dialog')).toHaveCount(0)
    await chart.click({ position: { x: box.width * 0.5, y: box.height / 2 } })
    await expect(page.getByRole('dialog')).toContainText('Add note')
  })

  test('blocks Create property at the plan limit', async ({ page }) => {
    await mockAppwriteApi(page, { planPropertyLimit: 1 })
    await page.goto(`/projects/${PROJECT_ID}/analytics`, {
      waitUntil: 'domcontentloaded',
    })

    await expect(
      page.getByText("You've reached the limit of 1 analytics property"),
    ).toBeVisible({ timeout: 30_000 })
    // A disabled header create renders as an aria-disabled span, not a link.
    await expect(
      page.locator('[aria-disabled]').filter({ hasText: 'Create property' }),
    ).toBeVisible()
    await expect(
      page.getByRole('link', { name: 'Create property' }),
    ).toHaveCount(0)
    await attachScreenshot(page, 'analytics-property-limit')
  })

  test('leaves Create property on below the plan limit', async ({ page }) => {
    await mockAppwriteApi(page, { planPropertyLimit: 5 })
    await page.goto(`/projects/${PROJECT_ID}/analytics`, {
      waitUntil: 'domcontentloaded',
    })

    await expect(page.getByText('Acme site').first()).toBeVisible({
      timeout: 30_000,
    })
    await expect(
      page.getByRole('link', { name: 'Create property' }),
    ).toBeVisible()
    await expect(page.getByText("You've reached the limit of")).toHaveCount(0)
  })

  test('blocks the create form at the plan limit', async ({ page }) => {
    await mockAppwriteApi(page, { planPropertyLimit: 1 })
    await page.goto(`/projects/${PROJECT_ID}/analytics/add`, {
      waitUntil: 'domcontentloaded',
    })

    await expect(page.getByTestId('analytics-property-plan-limit')).toHaveText(
      'Your current plan includes up to 1 analytics property per project. Upgrade your plan to create another.',
      { timeout: 30_000 },
    )
    await expect(
      page.getByRole('button', { name: 'Create property' }),
    ).toBeDisabled()
  })

  test('holds the create form until the plan limit is known', async ({
    page,
  }) => {
    let releaseCount = () => {}
    const countGate = new Promise<void>((resolve) => {
      releaseCount = resolve
    })
    await mockAppwriteApi(page, { planPropertyLimit: 5, countGate })
    const counting = page.waitForRequest((request) =>
      isPropertyCount(new URL(request.url())),
    )
    await page.goto(`/projects/${PROJECT_ID}/analytics/add`, {
      waitUntil: 'domcontentloaded',
    })

    // The Analytics loader waits for the count, so the form is not there to
    // submit before the limit is known
    await counting
    const create = page.getByRole('button', { name: 'Create property' })
    await expect(create).toHaveCount(0)
    releaseCount()
    await expect(create).toBeEnabled({ timeout: 30_000 })
    await expect(page.getByTestId('analytics-property-plan-limit')).toHaveCount(
      0,
    )
  })

  test('turns user identification on', async ({ page }) => {
    const mock = await mockAppwriteApi(page)
    await openProperty(page, '/settings')

    const toggle = page.locator('#property-identify-users')
    await expect(toggle).not.toBeChecked({ timeout: 30_000 })
    await toggle.click()
    await expect(page.getByText('User identification enabled')).toBeVisible()
    await expect(toggle).toBeChecked()
    expect(mock.patches.map((patch) => patch.postDataJSON())).toEqual([
      { identifyUsers: true },
    ])
    await attachScreenshot(page, 'settings-identify-users')
  })

  test('turns analytics on for a site', async ({ page }) => {
    const mock = await mockAppwriteApi(page)
    await page.goto(`/projects/${PROJECT_ID}/sites/${SITE_ID}/settings`, {
      waitUntil: 'domcontentloaded',
    })

    const toggle = page.locator('#site-analytics')
    await expect(toggle).not.toBeChecked({ timeout: 30_000 })
    await expect(
      page.getByRole('link', { name: 'View analytics' }),
    ).toHaveCount(0)
    await toggle.click()
    await page
      .locator('div.rounded-xl')
      .filter({ has: toggle })
      .getByRole('button', { name: 'Update', exact: true })
      .click()
    await expect(page.getByText('Analytics enabled')).toBeVisible()
    expect(mock.siteAnalytics.map((patch) => patch.postDataJSON())).toEqual([
      { enabled: true },
    ])
    await expect(
      page.getByRole('link', { name: 'View analytics' }),
    ).toHaveAttribute(
      'href',
      `/projects/${PROJECT_ID}/analytics/${PROPERTY_ID}`,
    )
    await attachScreenshot(page, 'site-settings-analytics')
  })

  test('turns the site switch back off when the update fails', async ({
    page,
  }) => {
    const mock = await mockAppwriteApi(page, { propertyLimitReached: true })
    await page.goto(`/projects/${PROJECT_ID}/sites/${SITE_ID}/settings`, {
      waitUntil: 'domcontentloaded',
    })

    const toggle = page.locator('#site-analytics')
    const siteCard = page.locator('div.rounded-xl').filter({ has: toggle })
    const update = siteCard.getByRole('button', { name: 'Update', exact: true })
    await expect(toggle).not.toBeChecked({ timeout: 30_000 })
    await expect(siteCard).toContainText('billed as analytics usage')
    await toggle.click()
    await expect(siteCard).not.toContainText('script-src')
    await update.click()

    await expect(
      page.getByText('You have reached the limit for analytics properties'),
    ).toBeVisible()
    await expect(toggle).not.toBeChecked()
    await expect(update).toBeDisabled()
    await expect(siteCard).toContainText('Disabled - no tracker is added.')
    expect(mock.siteAnalytics).toHaveLength(1)
    await attachScreenshot(page, 'site-settings-analytics-limit')
  })

  /** The site Overview's Analytics card (the site has no domain to match). */
  async function openSiteOverviewCard(page: Page) {
    await page.goto(`/projects/${PROJECT_ID}/sites/${SITE_ID}`, {
      waitUntil: 'domcontentloaded',
    })
    const card = page.locator('div.rounded-xl').filter({
      has: page.getByRole('heading', { name: 'Analytics', exact: true }),
    })
    await expect(card).toContainText('Not tracking this site yet', {
      timeout: 30_000,
    })
    return card
  }

  test('enables analytics from the site Overview card', async ({ page }) => {
    const mock = await mockAppwriteApi(page)
    const card = await openSiteOverviewCard(page)

    await expect(card).toContainText('billed as analytics usage')
    await card.getByRole('button', { name: 'Enable analytics' }).click()

    await expect(page.getByText('Analytics enabled')).toBeVisible()
    expect(mock.siteAnalytics.map((patch) => patch.postDataJSON())).toEqual([
      { enabled: true },
    ])
    // Same call as the Settings switch: no wizard, and the card now shows
    // the property the switch linked, with the tracker already injected.
    await expect(page).toHaveURL(
      new RegExp(`/projects/${PROJECT_ID}/sites/${SITE_ID}$`),
    )
    await expect(
      card.getByRole('link', { name: 'View analytics' }),
    ).toHaveAttribute(
      'href',
      `/projects/${PROJECT_ID}/analytics/${PROPERTY_ID}`,
    )
    await expect(card).toContainText('Acme site · Last 24 hours')
    await expect(
      card.getByRole('button', { name: 'Install tracking' }),
    ).toHaveCount(0)
    await attachScreenshot(page, 'site-overview-analytics-enabled')
  })

  test('keeps the site Overview card unlinked when enabling fails', async ({
    page,
  }) => {
    const mock = await mockAppwriteApi(page, { propertyLimitReached: true })
    const card = await openSiteOverviewCard(page)
    const enable = card.getByRole('button', { name: 'Enable analytics' })

    await enable.click()

    await expect(
      page.getByText('You have reached the limit for analytics properties'),
    ).toBeVisible()
    await expect(enable).toBeEnabled()
    await expect(card).toContainText('Not tracking this site yet')
    expect(mock.siteAnalytics).toHaveLength(1)
  })

  test('blocks Enable analytics on the site Overview card at the plan limit', async ({
    page,
  }) => {
    const mock = await mockAppwriteApi(page, { planPropertyLimit: 1 })
    const card = await openSiteOverviewCard(page)

    await expect(
      card.getByRole('button', { name: 'Enable analytics' }),
    ).toBeDisabled()
    await expect(card).toContainText(
      'Your current plan includes up to 1 analytics property per project.',
    )
    expect(mock.siteAnalytics).toHaveLength(0)
    await attachScreenshot(page, 'site-overview-analytics-limit')
  })
})

test.describe('auth user analytics (mocked API)', () => {
  test.beforeEach(async ({ page }) => {
    await page.setViewportSize({ width: 1440, height: 900 })
    await useProfile(page)
  })

  async function openUserAnalytics(page: Page) {
    await page.goto(
      `/projects/${PROJECT_ID}/auth/users/${PROJECT_USER.$id}/analytics`,
      { waitUntil: 'domcontentloaded' },
    )
  }

  test("summarises the user's activity and details each property", async ({
    page,
  }) => {
    const mock = await mockAppwriteApi(page, {
      identifyUsers: true,
      hasUsers: true,
    })
    await openUserAnalytics(page)

    // Top-level numbers, in the tiles Functions and Sites open with.
    const tile = (label: string) =>
      page
        .locator('div.grid > div')
        .filter({ has: page.getByText(label, { exact: true }) })
        .first()
    await expect(tile('Events')).toContainText('13', { timeout: 30_000 })
    await expect(tile('Visits')).toContainText('3')
    await expect(tile('Pageviews')).toContainText('8')
    await expect(tile('Active days')).toContainText('of 30')
    // The mock's last event is two hours ago.
    await expect(tile('Last seen')).toContainText(/Today|Yesterday/)

    await expect(page.getByRole('heading', { name: 'Activity' })).toBeVisible()

    // One row per property, linking to the user's page in that property.
    const row = page.getByRole('row').filter({ hasText: 'Acme site' })
    await expect(row).toContainText('13')
    // Every row is two lines: the type, then where it runs.
    await expect(row).toContainText('Web · acme.example')
    await expect(
      row.getByRole('link', { name: 'View in analytics: Acme site' }),
    ).toHaveAttribute(
      'href',
      `/projects/${PROJECT_ID}/analytics/${PROPERTY_ID}/users/user-a`,
    )

    // The most recently active property opens in place: custom events only,
    // pages by views.
    const toggle = row.getByRole('button', { name: /Acme site/ })
    await expect(toggle).toHaveAttribute('aria-expanded', 'true')
    const detail = page.locator(`#user-analytics-${PROPERTY_ID}`)
    await expect(detail.getByText('signup')).toBeVisible()
    await expect(detail.getByText('pageview', { exact: true })).toHaveCount(0)
    const pages = detail.getByText(/^\/(docs|pricing)$/)
    await expect(pages.first()).toHaveText('/docs')
    // Pages count pageviews, not every event on the page.
    expect(
      mock.metrics.some(
        (url) =>
          listParam(url, 'dimensions')[0] === 'page' &&
          listParam(url, 'queries').some((query) =>
            query.includes('pageview'),
          ) &&
          listParam(url, 'queries').some((query) => query.includes('user-a')),
      ),
    ).toBe(true)
    await attachScreenshot(page, 'auth-user-analytics')

    // Closes and reopens in place.
    await toggle.click()
    await expect(detail).toHaveCount(0)
    await toggle.click()
    await expect(detail.getByText('signup')).toBeVisible()

    await row
      .getByRole('link', { name: 'View in analytics: Acme site' })
      .click()
    await expect(page).toHaveURL(
      new RegExp(`/analytics/${PROPERTY_ID}/users/user-a$`),
    )
  })

  test('explains user identification when no property records users', async ({
    page,
  }) => {
    await mockAppwriteApi(page)
    await openUserAnalytics(page)

    await expect(
      page.getByText('Link Jane Cooper to their analytics'),
    ).toBeVisible({ timeout: 30_000 })
    await expect(
      page.getByRole('link', { name: 'Open property settings' }),
    ).toHaveAttribute(
      'href',
      `/projects/${PROJECT_ID}/analytics/${PROPERTY_ID}/settings`,
    )
    await attachScreenshot(page, 'auth-user-analytics-off')
  })
})

import type { Page, Route } from '@playwright/test'
import type { Models } from '@appwrite.io/console'
import { expect, test } from './fixtures'

/**
 * Messaging opens on an Overview fed by the Messaging worker's usage metrics,
 * the messages list lives on its own Messages tab at `/messaging/messages`,
 * the Usage page breaks deliveries down by message, channel and provider, and
 * a provider's page shows its service's deliveries, a sent message reads as
 * its own overview with a deliveries chart, and a topic names its subscribers
 * by address and device.
 *
 * The Appwrite API is mocked at the network layer and the real console pages are
 * asserted.
 */

const NOW = '2026-10-28T09:30:00.000+00:00'

const OWNER_ROLES = ['owner'] satisfies Models.Roles['roles']
const OWNER_SCOPES = [
  'projects.read',
  'projects.write',
  'messages.read',
  'messages.write',
  'topics.read',
  'topics.write',
  'providers.read',
  'providers.write',
  'billing.read',
] satisfies Models.Roles['scopes']
const SERVICES = ['account', 'project', 'messaging', 'users'] as const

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
  billingPlan: 'tier-1',
  billingEmail: ACCOUNT.email,
  status: 'active',
  prefs: {},
} satisfies Partial<Models.Organization<Models.Preferences>>

const PROJECT_ID = 'proj0000000000000000001'

const PROJECT = {
  $id: PROJECT_ID,
  $createdAt: NOW,
  $updatedAt: NOW,
  name: 'Acme Docs',
  teamId: ORGANIZATION.$id,
  region: 'default',
  status: 'active',
  // The SDK types service ids as enums, so the literals need the cast.
  services: SERVICES.map(($id) => ({
    $id,
    enabled: true,
  })) as Models.Project['services'],
} satisfies Partial<Models.Project>

function message(
  index: number,
  providerType: 'email' | 'sms' | 'push',
  status: string,
  data: Record<string, unknown>,
  deliveredTotal: number,
) {
  const createdAt = new Date(Date.parse(NOW) - index * 3_600_000).toISOString()
  return {
    $id: `msg${String(index + 1).padStart(17, '0')}`,
    $createdAt: createdAt,
    $updatedAt: createdAt,
    providerType,
    topics: [],
    users: [],
    targets: [],
    scheduledAt:
      status === 'scheduled' ? '2026-10-29T09:00:00.000+00:00' : null,
    deliveredAt: status === 'sent' || status === 'failed' ? createdAt : null,
    deliveryErrors: status === 'failed' ? ['Invalid phone number'] : [],
    deliveredTotal,
    data,
    status,
  }
}

const TOPICS = ['Product updates', 'Order alerts', 'Security'].map(
  (name, index) => ({
    $id: `topic${String(index + 1).padStart(15, '0')}`,
    $createdAt: NOW,
    $updatedAt: NOW,
    name,
    emailTotal: 120,
    smsTotal: 20,
    pushTotal: 340,
    subscribe: ['users'],
  }),
)

const ALICE = 'user000000000000000alice'
const BOB = 'user0000000000000000bob'

/** Push targets are named after their token unless the app names them. */
const FCM_TOKEN =
  'cSctXXDfTpGAL6ClRA1ffu:APA91bE6lh-jaPtjXdKaL2flTvcWRHhao9k_cnCPRIpacNXE841xcLEXPdew'
const APNS_TOKEN =
  '803596f4e54fbc7458e0b2e7c3e4cc2f1ad28e24f3b4af0d20703cde5343c0af'

function target(
  index: number,
  userId: string,
  providerIndex: number,
  providerType: 'email' | 'sms' | 'push',
  identifier: string,
  name: string,
  expired = false,
) {
  return {
    $id: `target${String(index + 1).padStart(14, '0')}`,
    $createdAt: NOW,
    $updatedAt: NOW,
    name,
    userId,
    providerId: `prov${String(providerIndex + 1).padStart(16, '0')}`,
    providerType,
    identifier,
    expired,
  }
}

const TARGETS = [
  target(0, ALICE, 0, 'email', 'alice@example.com', 'alice@example.com'),
  target(1, BOB, 2, 'push', FCM_TOKEN, FCM_TOKEN),
  target(2, ALICE, 3, 'push', APNS_TOKEN, 'iPhone 15', true),
]

const USERS = [
  { $id: ALICE, name: 'Alice Chen', email: 'alice@example.com' },
  { $id: BOB, name: 'Bob Okafor', email: 'bob@example.com' },
].map((user) => ({
  ...ACCOUNT,
  ...user,
  targets: TARGETS.filter((entry) => entry.userId === user.$id),
}))

/** Order alerts reaches every target above. */
const SUBSCRIBERS = TARGETS.map((entry, index) => ({
  $id: `sub${String(index + 1).padStart(17, '0')}`,
  $createdAt: NOW,
  $updatedAt: NOW,
  targetId: entry.$id,
  target: entry,
  userId: entry.userId,
  userName: USERS.find((user) => user.$id === entry.userId)?.name ?? '',
  topicId: TOPICS[1].$id,
  providerType: entry.providerType,
}))

/**
 * Sent two hours ago by the real clock, so its deliveries are inside the
 * plan's usage retention.
 */
const SENT_AT = new Date(Date.now() - 2 * 3_600_000).toISOString()

const SHIPPED = {
  ...message(
    1,
    'push',
    'sent',
    {
      title: 'Your order has shipped',
      body: 'Track it from your orders page.',
      priority: 'high',
      sound: 'default',
      data: { orderId: 'A-1042' },
    },
    1206,
  ),
  $createdAt: SENT_AT,
  $updatedAt: SENT_AT,
  deliveredAt: SENT_AT,
  topics: [TOPICS[1].$id],
  users: [ALICE],
  targets: [TARGETS[1].$id],
}

/** What the worker recorded for the shipped message, by provider service. */
const SHIPPED_TOTALS: Record<string, number> = {
  'messages.sent': 1206,
  'messages.failed': 31,
  'messages.push.fcm.sent': 884,
  'messages.push.fcm.failed': 25,
  'messages.push.apns.sent': 322,
  'messages.push.apns.failed': 6,
}

/** The shipped message went out over four minutes, ending at its send. */
function shippedPoints(metric: string) {
  const minute = 60_000
  const last = Math.floor(Date.parse(SENT_AT) / minute) * minute
  const values =
    metric === 'messages.failed' ? [6, 12, 9, 4] : [300, 420, 380, 106]
  return values.map((value, index) => ({
    time: new Date(last - (values.length - 1 - index) * minute).toISOString(),
    value,
  }))
}

/**
 * A push with data and no title or body, as an app sends one to run its own
 * code on Android: devices don't show it, the app does.
 */
const DATA_ONLY = message(
  6,
  'push',
  'sent',
  {
    data: {
      type: 'changelog',
      slug: '2026-10-27',
      title: 'Introducing Appwrite Reviews',
      message: 'AI code review for the pull requests in your repositories.',
    },
    priority: 'normal',
  },
  108,
)

/**
 * A data-only push that only tells the app to act, with nothing to show.
 * Sent an hour before the shipped one, inside retention, with no usage
 * recorded for it.
 */
const SYNC_AT = new Date(Date.parse(SENT_AT) - 3_600_000).toISOString()
const SYNC = {
  ...message(
    7,
    'push',
    'sent',
    {
      data: { type: 'sync', orderId: 'A-1042', version: '3', force: 'true' },
      priority: 'high',
    },
    40,
  ),
  $createdAt: SYNC_AT,
  $updatedAt: SYNC_AT,
  deliveredAt: SYNC_AT,
}

/** Newest first, as the messages list orders them. */
const MESSAGES = [
  message(0, 'email', 'sent', { subject: 'Your October invoice' }, 1842),
  SHIPPED,
  message(2, 'sms', 'failed', { content: 'Your sign-in code is 481 902' }, 12),
  message(3, 'email', 'scheduled', { subject: 'Product update: November' }, 0),
  message(4, 'push', 'draft', { title: 'Weekend sale starts now' }, 0),
  message(5, 'email', 'sent', { subject: 'Welcome to Acme Docs' }, 318),
  DATA_ONLY,
  SYNC,
]

function provider(
  index: number,
  name: string,
  service: string,
  type: 'email' | 'sms' | 'push',
  enabled = true,
) {
  return {
    $id: `prov${String(index + 1).padStart(16, '0')}`,
    $createdAt: NOW,
    $updatedAt: NOW,
    name,
    provider: service,
    enabled,
    type,
    credentials: {},
    options: {},
  }
}

const PROVIDERS = [
  provider(0, 'Transactional email', 'sendgrid', 'email'),
  provider(1, 'Sign-in codes', 'twilio', 'sms'),
  provider(2, 'Android', 'fcm', 'push'),
  provider(3, 'iOS', 'apns', 'push', false),
]

/** Window totals the Messaging worker would have recorded. */
const TOTALS: Record<string, number> = {
  'messages.email.sent': 2160,
  'messages.email.failed': 14,
  'messages.sms.sent': 412,
  'messages.sms.failed': 9,
  'messages.push.sent': 1206,
  'messages.push.failed': 31,
  'messages.email.sendgrid.sent': 2160,
  'messages.email.sendgrid.failed': 14,
  'messages.sms.twilio.sent': 412,
  'messages.sms.twilio.failed': 9,
  'messages.push.fcm.sent': 884,
  'messages.push.fcm.failed': 25,
  'messages.push.apns.sent': 322,
  'messages.push.apns.failed': 6,
}

/** Hourly shape that peaks mid-day, scaled per metric. */
function hourlyValue(metric: string, index: number) {
  const scale = metric.endsWith('.failed')
    ? 2
    : metric === 'messages.sent'
      ? 160
      : 40
  return Math.round(scale * (1 + Math.sin(index / 3.2)) + (index % 5))
}

function seriesPoints(metric: string, startAt: string, endAt: string) {
  const hour = 3_600_000
  const start = Math.floor(Date.parse(startAt) / hour) * hour
  const end = Date.parse(endAt)
  const points = []
  for (let time = start, index = 0; time <= end && index < 72; index++) {
    points.push({
      time: new Date(time).toISOString(),
      value: hourlyValue(metric, index),
    })
    time += hour
  }
  return points
}

function listParam(url: URL, name: string) {
  return [...url.searchParams.entries()]
    .filter(([key]) => key === name || key.startsWith(`${name}[`))
    .map(([, value]) => value)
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

/** The push provider metrics the Messages list asks for, by provider service. */
const PUSH_PROVIDER_METRICS = ['fcm', 'apns', 'appwrite'].flatMap((service) => [
  `messages.push.${service}.sent`,
  `messages.push.${service}.failed`,
])

/** Message IDs each Messages-list push deliveries request asked for. */
type PushDeliveryRequests = string[][]

/** The values of one `equal` query among a request's `queries`. */
function equalValues(url: URL, attribute: string): string[] | undefined {
  for (const query of listParam(url, 'queries')) {
    const parsed = JSON.parse(query) as {
      method: string
      attribute: string
      values: string[]
    }
    if (parsed.method === 'equal' && parsed.attribute === attribute)
      return parsed.values
  }
  return undefined
}

/** Every `/v1` call, on any region host, is answered here; the app itself is served live. */
async function mockAppwriteApi(page: Page): Promise<PushDeliveryRequests> {
  const pushDeliveryRequests: PushDeliveryRequests = []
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

    if (apiPath === '/messaging/messages')
      return json(200, { total: MESSAGES.length, messages: MESSAGES })
    const messagePath = apiPath.match(
      /^\/messaging\/messages\/([^/]+)(\/targets)?$/,
    )
    const foundMessage = MESSAGES.find(
      (entry) => entry.$id === messagePath?.[1],
    )
    if (foundMessage && messagePath?.[2]) {
      const targets = TARGETS.filter((entry) =>
        (foundMessage.targets as string[]).includes(entry.$id),
      )
      return json(200, { total: targets.length, targets })
    }
    if (foundMessage) return json(200, foundMessage)
    if (apiPath === `/messaging/topics/${TOPICS[1].$id}/subscribers`)
      return json(200, { total: SUBSCRIBERS.length, subscribers: SUBSCRIBERS })
    const foundTopic = TOPICS.find(
      (entry) => apiPath === `/messaging/topics/${entry.$id}`,
    )
    if (foundTopic) return json(200, foundTopic)
    const foundUser = USERS.find((entry) => apiPath === `/users/${entry.$id}`)
    if (foundUser) return json(200, foundUser)
    if (apiPath === '/storage/buckets')
      return json(200, { total: 0, buckets: [] })
    if (apiPath === '/messaging/topics')
      return json(200, { total: TOPICS.length, topics: TOPICS })
    if (apiPath === '/messaging/providers')
      return json(200, { total: PROVIDERS.length, providers: PROVIDERS })
    const providerId = apiPath.match(/^\/messaging\/providers\/([^/]+)$/)?.[1]
    const found = PROVIDERS.find((entry) => entry.$id === providerId)
    if (found) return json(200, found)

    if (apiPath === '/usage/events') {
      const metrics = listParam(url, 'metrics')
      // The Messages list: every sent push on the page, split by message.
      if (
        metrics.length > 0 &&
        metrics.every((metric) => PUSH_PROVIDER_METRICS.includes(metric)) &&
        listParam(url, 'dimensions').join() === 'resourceId' &&
        !url.searchParams.get('interval')
      ) {
        const messageIds = equalValues(url, 'resourceId') ?? []
        expect(equalValues(url, 'resourceType')).toEqual(['message'])
        pushDeliveryRequests.push(messageIds)
        return json(200, {
          interval: '',
          metrics: metrics.map((metric) => ({
            metric,
            points: messageIds.includes(SHIPPED.$id)
              ? [
                  {
                    value: SHIPPED_TOTALS[metric] ?? 0,
                    resourceId: SHIPPED.$id,
                  },
                ].filter((point) => point.value > 0)
              : [],
          })),
        })
      }
      const dimensions = listParam(url, 'dimensions')
      const interval = url.searchParams.get('interval')
      const startAt = url.searchParams.get('startAt') ?? NOW
      const endAt = url.searchParams.get('endAt') ?? NOW
      // Scoped to one message: the shipped one's own burst and totals.
      const forMessage = listParam(url, 'queries').some((query) =>
        query.includes(SHIPPED.$id),
      )
      if (forMessage) {
        return json(200, {
          interval: interval ?? '',
          metrics: metrics.map((metric) => ({
            metric,
            points: interval
              ? shippedPoints(metric)
              : [{ value: SHIPPED_TOTALS[metric] ?? 0, time: endAt }],
          })),
        })
      }
      return json(200, {
        interval: interval ?? '',
        metrics: metrics.map((metric) => ({
          metric,
          points: interval
            ? seriesPoints(metric, startAt, endAt)
            : dimensions.includes('resourceId')
              ? MESSAGES.filter((entry) => entry.deliveredTotal > 0).map(
                  (entry) => ({
                    value: entry.deliveredTotal,
                    resourceId: entry.$id,
                    resourceType: 'message',
                  }),
                )
              : [{ value: TOTALS[metric] ?? 0, time: endAt }],
        })),
      })
    }
    if (apiPath === '/usage/gauges') {
      const startAt = url.searchParams.get('startAt') ?? NOW
      const endAt = url.searchParams.get('endAt') ?? NOW
      return json(200, {
        interval: url.searchParams.get('interval') ?? '1h',
        metrics: listParam(url, 'metrics').map((metric) => ({
          metric,
          points: seriesPoints('gauge', startAt, endAt).map((point, index) => ({
            ...point,
            value: metric === 'targets' ? 5120 + index * 6 : TOPICS.length,
          })),
        })),
      })
    }

    if (apiPath === '/account') return json(200, ACCOUNT)
    // GET returns the prefs, PATCH the updated user.
    if (apiPath === '/account/prefs') {
      return request.method() === 'PATCH'
        ? json(200, { ...ACCOUNT, prefs: request.postDataJSON().prefs })
        : json(200, ACCOUNT.prefs)
    }
    if (apiPath === '/account/sessions')
      return json(200, { total: 0, sessions: [] })
    if (apiPath === '/health/version') return json(200, { version: '1.8.0' })
    if (apiPath === '/locale')
      return json(200, {
        ip: '203.0.113.10',
        countryCode: 'DE',
        country: 'Germany',
        continentCode: 'EU',
        continent: 'Europe',
        eu: true,
        currency: 'EUR',
      })
    if (apiPath === '/locale/codes')
      return json(200, { total: 0, localeCodes: [] })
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

  return pushDeliveryRequests
}

/** Pins the console profile, so the spec never relies on the endpoint's. */
async function useProfile(page: Page) {
  await page.addInitScript(() => {
    window.localStorage.setItem(
      'debug:consoleProfile',
      JSON.stringify({ id: 'cloud', features: {} }),
    )
  })
}

async function attachScreenshot(page: Page, name: string) {
  await test.info().attach(name, {
    body: await page.screenshot({ animations: 'disabled', fullPage: true }),
    contentType: 'image/png',
  })
}

function card(page: Page, title: string, chrome = 'rounded-xl') {
  return page
    .getByRole('heading', { name: title, exact: true })
    .locator(`xpath=ancestor::div[contains(@class, "${chrome}")][1]`)
}

test.describe('messaging overview (mocked API)', () => {
  let pushDeliveryRequests: PushDeliveryRequests

  test.beforeEach(async ({ page }) => {
    await page.setViewportSize({ width: 1440, height: 900 })
    await useProfile(page)
    pushDeliveryRequests = await mockAppwriteApi(page)
  })

  test('opens Messaging on the overview', async ({ page }) => {
    await page.goto(`/projects/${PROJECT_ID}/messaging`, {
      waitUntil: 'domcontentloaded',
    })
    const recent = card(page, 'Recent messages')
    await expect(recent).toBeVisible({ timeout: 30_000 })

    // Five newest, so the oldest message stays on the Messages tab.
    await expect(recent.getByRole('row')).toHaveCount(6)
    await expect(recent.getByText('Your October invoice')).toBeVisible()
    await expect(recent.getByText('Welcome to Acme Docs')).toHaveCount(0)
    await expect(recent.getByText('1.8K')).toBeVisible()

    // Creating a message starts from the card, not an empty page toolbar.
    const create = page.getByRole('button', { name: 'Create message' })
    await expect(create).toHaveCount(1)
    await expect(
      recent.getByRole('button', { name: 'Create message' }),
    ).toBeVisible()

    // Three of the four providers are enabled.
    await expect(page.getByText('3 of 4')).toBeVisible()

    // Most sent first, then most failed.
    const channels = card(page, 'Channels')
    await expect(channels.locator('span[title]')).toHaveText([
      'Email',
      'Push',
      'SMS',
    ])
    // 2,160 of 2,174 email deliveries got through.
    await expect(channels.getByText('99.3%')).toBeVisible()

    const providers = card(page, 'Providers')
    await expect(providers.locator('span[title]')).toHaveText([
      'SendGrid',
      'Firebase Cloud Messaging',
      'Twilio',
      'Apple Push Notifications',
    ])
    await expect(providers.getByText('Mailgun')).toHaveCount(0)

    await expect(card(page, 'Deliveries').getByText('Failed')).toBeVisible()
    await attachScreenshot(page, 'messaging-overview')
  })

  test('lists every message on the Messages tab', async ({ page }) => {
    await page.goto(`/projects/${PROJECT_ID}/messaging`, {
      waitUntil: 'domcontentloaded',
    })
    await card(page, 'Recent messages')
      .getByRole('link', { name: 'View all' })
      .click()

    await expect(page).toHaveURL(
      new RegExp(`/projects/${PROJECT_ID}/messaging/messages$`),
    )
    await expect(page.getByPlaceholder('Search messages...')).toBeVisible()
    await expect(page.getByText('Welcome to Acme Docs')).toBeVisible()
    // A data-only push reads as its data, not as an empty message: by the
    // title the app shows from it, or by its keys when it carries none.
    const dataOnly = page.getByRole('row').filter({ hasText: 'Data only' })
    await expect(dataOnly).toHaveCount(2)
    await expect(
      dataOnly.getByText('Introducing Appwrite Reviews'),
    ).toBeVisible()
    await expect(dataOnly.getByText('type, orderId, version, +1')).toBeVisible()
    await expect(page.getByText('No content')).toHaveCount(0)

    // A sent push lists the providers it went through, with what each sent
    // and missed, by provider logo and name rather than by platform.
    const row = (text: string) =>
      page.getByRole('row').filter({ hasText: text })
    const hoverCard = page.locator('[data-slot="hover-card-content"]')
    await row('Your order has shipped')
      .getByText('push', { exact: true })
      .hover()
    await expect(hoverCard.getByText('Firebase Cloud Messaging')).toBeVisible()
    await expect(hoverCard.getByText('Apple Push Notifications')).toBeVisible()
    for (const count of ['884', '25', '322', '6']) {
      await expect(hoverCard.getByText(count, { exact: true })).toBeVisible()
    }
    await attachScreenshot(page, 'messaging-messages-push-deliveries')

    // A sent push with nothing recorded says so.
    await page.mouse.move(0, 0)
    await expect(hoverCard).toHaveCount(0)
    await row('type, orderId, version, +1')
      .getByText('push', { exact: true })
      .hover()
    await expect(
      hoverCard.getByText('No deliveries recorded for this message'),
    ).toBeVisible()

    // Other channels and drafts have no card.
    const trigger = '[data-slot="hover-card-trigger"]'
    for (const text of [
      'Your October invoice',
      'Your sign-in code is 481 902',
      'Weekend sale starts now',
    ]) {
      await expect(row(text).locator(trigger)).toHaveCount(0)
    }

    // One request for the whole page, for its sent pushes only.
    expect(pushDeliveryRequests).toHaveLength(1)
    const sentPushes = MESSAGES.filter(
      (entry) => entry.providerType === 'push' && entry.status === 'sent',
    ).map((entry) => entry.$id)
    expect(pushDeliveryRequests[0]).toEqual(
      expect.arrayContaining([SHIPPED.$id, SYNC.$id]),
    )
    expect(pushDeliveryRequests[0].every((id) => sentPushes.includes(id))).toBe(
      true,
    )
    await attachScreenshot(page, 'messaging-messages')
  })

  test('breaks deliveries down on the Usage page', async ({ page }) => {
    await page.goto(`/projects/${PROJECT_ID}/usage/messaging`, {
      waitUntil: 'domcontentloaded',
    })
    const top = card(page, 'Top messages', 'rounded-lg')
    // Rows are named after the message's subject or title.
    await expect(top.getByText('Your October invoice')).toBeVisible({
      timeout: 30_000,
    })
    // Data-only pushes go by their data's title, or by its keys.
    await expect(top.getByText('Introducing Appwrite Reviews')).toBeVisible()
    await expect(top.getByText('type, orderId, version, +1')).toBeVisible()
    await expect(
      card(page, 'Providers', 'rounded-lg').getByText('Twilio'),
    ).toBeVisible()
    await expect(
      card(page, 'Channels', 'rounded-lg').getByText('Push', { exact: true }),
    ).toBeVisible()
    await expect(
      page.getByRole('heading', { name: 'Failed messages', exact: true }),
    ).toBeVisible()
    await expect(
      page.getByRole('heading', { name: 'Targets', exact: true }),
    ).toBeVisible()
    await attachScreenshot(page, 'messaging-usage')
  })

  test('shows a sent message as its overview', async ({ page }) => {
    await page.goto(`/projects/${PROJECT_ID}/messaging/${SHIPPED.$id}`, {
      waitUntil: 'domcontentloaded',
    })
    const deliveries = card(page, 'Deliveries')
    await expect(deliveries).toBeVisible({ timeout: 30_000 })

    // A sent message can no longer change, so it reads instead of editing.
    await expect(page.getByRole('link', { name: 'Overview' })).toBeVisible()
    await expect(page.getByRole('link', { name: 'Compose' })).toHaveCount(0)
    await expect(page.locator('input:disabled, textarea:disabled')).toHaveCount(
      0,
    )

    // 1,206 of 1,237 got through.
    await expect(page.getByText('97.4%')).toBeVisible()
    await expect(deliveries.getByText('31', { exact: true })).toBeVisible()
    await expect(
      // Empty buckets draw no bar; the send's minutes do.
      deliveries.locator('.recharts-bar-rectangle path').first(),
    ).toBeVisible()
    await expect(deliveries.locator('span[title]')).toHaveText([
      'Firebase Cloud Messaging',
      'Apple Push Notifications',
    ])

    const content = card(page, 'Content')
    await expect(
      content.getByText('Track it from your orders page.'),
    ).toBeVisible()
    await expect(content.getByText('High', { exact: true })).toBeVisible()
    await expect(content.getByText('A-1042')).toBeVisible()

    const recipients = card(page, 'Recipients')
    await expect(
      recipients.getByText('1 topic, 1 user, 1 target'),
    ).toBeVisible()
    await expect(recipients.getByText('Order alerts')).toBeVisible()
    await expect(recipients.getByText('Alice Chen')).toBeVisible()
    // A device named after its token reads as a device, not the token.
    await expect(
      recipients.getByText('Push device', { exact: true }),
    ).toBeVisible()
    await attachScreenshot(page, 'messaging-message')
  })

  test('shows a data-only push as its data', async ({ page }) => {
    await page.goto(`/projects/${PROJECT_ID}/messaging/${DATA_ONLY.$id}`, {
      waitUntil: 'domcontentloaded',
    })
    const content = card(page, 'Content')
    await expect(content.getByText('Data-only push')).toBeVisible({
      timeout: 30_000,
    })
    await expect(content.getByText('No title')).toHaveCount(0)
    await expect(content.getByText('No content')).toHaveCount(0)
    await expect(
      content.getByText('Introducing Appwrite Reviews'),
    ).toBeVisible()
    await attachScreenshot(page, 'messaging-data-only-message')
  })

  test('names topic subscribers by address and device', async ({ page }) => {
    await page.goto(
      `/projects/${PROJECT_ID}/messaging/topics/${TOPICS[1].$id}`,
      { waitUntil: 'domcontentloaded' },
    )
    const table = page.getByRole('table')
    await expect(table.getByText('alice@example.com')).toBeVisible({
      timeout: 30_000,
    })
    await expect(table.getByText('iPhone 15')).toBeVisible()
    await expect(table.getByText('Expired')).toBeVisible()
    await expect(table.getByText('Push device')).toBeVisible()
    await expect(table.getByText(FCM_TOKEN)).toHaveCount(0)
    await expect(table.getByText('Bob Okafor')).toBeVisible()
    // The provider each target goes out through.
    await expect(table.getByText('Android')).toBeVisible()
    await attachScreenshot(page, 'messaging-topic')
  })

  test("shows a provider's deliveries", async ({ page }) => {
    await page.goto(
      `/projects/${PROJECT_ID}/messaging/providers/${PROVIDERS[1].$id}`,
      { waitUntil: 'domcontentloaded' },
    )
    const deliveries = card(page, 'Deliveries')
    await expect(deliveries).toBeVisible({ timeout: 30_000 })
    await expect(deliveries.getByText('Last 24 hours')).toBeVisible()
    await expect(deliveries.getByText('Sent', { exact: true })).toBeVisible()
    await attachScreenshot(page, 'messaging-provider')
  })
})

import type { Locator, Page } from '@playwright/test'
import { expect, test } from './fixtures'
import {
  createAIState,
  mockAIApi,
  PROJECT,
  queriesOf,
  requestsSent as sent,
  unansweredProductCalls,
  type AIState,
} from './helpers/ai-api'

/**
 * Links between the AI pages and the rest of the project: from what a
 * generation used to its generations, and from a generation to what it used
 * or what makes it fail.
 *
 * The API is mocked at the network layer (`helpers/ai-api.ts`).
 */

const BASE = `/projects/${PROJECT.$id}`
const AI = `${BASE}/ai`

async function open(
  page: Page,
  path: string,
  state: AIState = createAIState(),
  features?: Record<string, boolean>,
) {
  await mockAIApi(
    page,
    String(test.info().project.use.baseURL),
    state,
    features,
  )
  await page.goto(path, { waitUntil: 'domcontentloaded' })
  return state
}

const drawer = (page: Page) => page.getByRole('dialog')

const rows = (page: Page) => page.locator('tbody tr')

const viewGenerations = (
  scope: Page | Locator,
  role: 'link' | 'menuitem' = 'link',
) => scope.getByRole(role, { name: 'View generations' })

/** The filters of the last list of generations the Console asked for. */
const listFilters = (state: AIState) =>
  sent(state, 'GET', '/ai/generations')
    .slice(-1)
    .flatMap(({ url }) => queriesOf(url))
    .filter(({ attribute, method }) => attribute && !method.startsWith('order'))

/** The generations list, and what it is filtered by. */
async function expectGenerations(
  page: Page,
  state: AIState,
  filters: ReturnType<typeof listFilters>,
  ids: string[],
) {
  await expect(page).toHaveURL(new RegExp(`${AI}/generations\\?query=`))
  await expect(rows(page)).toHaveCount(ids.length)
  for (const id of ids) {
    await expect(rows(page).filter({ hasText: id })).toBeVisible()
  }
  await expect.poll(() => listFilters(state)).toEqual(filters)
}

test.describe('links to the generations of', () => {
  test('a guardrail, from its row menu', async ({ page }) => {
    const state = await open(page, `${AI}/guardrails`)
    await page
      .getByRole('button', { name: 'Actions for Customer data' })
      .click({ timeout: 30_000 })
    await viewGenerations(page, 'menuitem').click()
    await expectGenerations(
      page,
      state,
      [
        {
          method: 'contains',
          attribute: 'guardrailIds',
          values: ['customer-data'],
        },
      ],
      ['gen-text-async'],
    )
    // It shows as a filter, and can be taken off.
    await expect(
      page.getByRole('button', { name: /^Filters\s*1$/ }),
    ).toBeVisible()
    expect(unansweredProductCalls(state)).toEqual([])
  })

  test('an API key that may create them, from its menus', async ({ page }) => {
    const state = createAIState()
    state.keys.push({
      ...state.keys[0],
      $id: 'key-reports',
      name: 'Reports',
      scopes: ['databases.read'],
    })
    state.generations[0].apiKeyId = 'key-other'
    await open(page, `${BASE}/api-keys`, state)
    const actions = page.getByRole('button', { name: 'Actions', exact: true })
    await actions.last().click({ timeout: 30_000 })
    await expect(page.getByRole('menuitem', { name: 'Update' })).toBeVisible()
    await expect(viewGenerations(page, 'menuitem')).toHaveCount(0)
    await page.keyboard.press('Escape')

    await page.getByText('Backend', { exact: true }).click({ button: 'right' })
    await expect(viewGenerations(page, 'menuitem')).toBeVisible()
    await page.keyboard.press('Escape')

    await actions.first().click()
    await viewGenerations(page, 'menuitem').click()
    await expectGenerations(
      page,
      state,
      [{ method: 'equal', attribute: 'apiKeyId', values: ['key-backend'] }],
      [
        'gen-text-async',
        'gen-image',
        'gen-speech',
        'gen-text-failed',
        'gen-text-canceled',
        'gen-video',
      ],
    )
  })

  test('a provider and one of its models', async ({ page }) => {
    const state = await open(page, `${AI}/providers`)
    const ofOpenAI = {
      method: 'startsWith',
      attribute: 'model',
      values: ['openai/'],
    }
    await page
      .getByRole('button', { name: 'Actions for OpenAI production' })
      .click({ timeout: 30_000 })
    await viewGenerations(page, 'menuitem').click()
    await expectGenerations(page, state, [ofOpenAI], ['gen-text-async'])

    // A search of its models stays behind.
    await page.goto(`${AI}/providers/openai?search=terra`, {
      waitUntil: 'domcontentloaded',
    })
    await viewGenerations(page).click({ timeout: 30_000 })
    await expectGenerations(page, state, [ofOpenAI], ['gen-text-async'])

    // `appwrite` has no row menu, and answers by the exact name.
    await page.goto(`${AI}/providers/appwrite`, {
      waitUntil: 'domcontentloaded',
    })
    await page
      .getByRole('row')
      .filter({ hasText: 'gpt-5.2-mini' })
      .getByText('parameters supported')
      .click({ timeout: 30_000 })
    await viewGenerations(drawer(page)).click()
    await expectGenerations(
      page,
      state,
      [
        {
          method: 'equal',
          attribute: 'model',
          values: ['appwrite/gpt-5.2-mini'],
        },
      ],
      ['gen-text-canceled'],
    )
  })

  test('the usage of a provider and of one of its models', async ({ page }) => {
    const state = await open(page, `${AI}/providers`)
    // The page's filters, kept in the URL.
    const usageQuery = (url: string) =>
      JSON.parse(
        decodeURIComponent(new URL(url).searchParams.get('query') ?? '[]'),
      )
    await page
      .getByRole('button', { name: 'Actions for OpenAI production' })
      .click({ timeout: 30_000 })
    await page.getByRole('menuitem', { name: 'View usage' }).click()
    await expect(page).toHaveURL(new RegExp(`${BASE}/usage/ai\\?query=`))
    expect(usageQuery(page.url())).toEqual([
      { c: 'resourceId', o: 'startsWith', v: 'openai/' },
    ])

    await page.goto(`${AI}/providers/anthropic`, {
      waitUntil: 'domcontentloaded',
    })
    await page
      .getByRole('link', { name: 'View usage' })
      .click({ timeout: 30_000 })
    await expect(page).toHaveURL(new RegExp(`${BASE}/usage/ai\\?query=`))
    expect(usageQuery(page.url())).toEqual([
      { c: 'resourceId', o: 'startsWith', v: 'anthropic/' },
    ])

    await page.goto(`${AI}/providers/anthropic`, {
      waitUntil: 'domcontentloaded',
    })
    await page
      .getByRole('row')
      .filter({ hasText: 'claude-haiku-5-5' })
      .getByText('200K')
      .click({ timeout: 30_000 })
    await drawer(page).getByRole('link', { name: 'View usage' }).click()
    await expect(page).toHaveURL(new RegExp(`${BASE}/usage/ai\\?query=`))
    expect(usageQuery(page.url())).toEqual([
      { c: 'resourceId', o: 'equal', v: 'anthropic/claude-haiku-5-5' },
    ])
    // The usage page asks for the model's events only.
    await expect
      .poll(() =>
        sent(state, 'GET', '/usage/events').some((request) =>
          queriesOf(request.url).some(
            (query) =>
              query.method === 'equal' &&
              query.attribute === 'resourceId' &&
              (query.values as string[])[0] === 'anthropic/claude-haiku-5-5',
          ),
        ),
      )
      .toBe(true)
  })

  test('the period on the usage page', async ({ page }) => {
    const state = await open(page, `${BASE}/usage/ai`)
    const link = viewGenerations(page)
    await expect(link).toBeVisible({ timeout: 30_000 })
    await link.click()
    await expect(page).toHaveURL(new RegExp(`${AI}/generations\\?query=`))
    await expect.poll(() => listFilters(state)).toHaveLength(1)
    const [period] = listFilters(state)
    expect(period).toMatchObject({ method: 'between', attribute: '$createdAt' })
    const [from, to] = (period.values as string[]).map(Date.parse)
    expect(to - from).toBeGreaterThan(0)
  })
})

test.describe('links from a generation to', () => {
  test('its provider, model and API key', async ({ page }) => {
    const state = await open(page, `${AI}?generationId=gen-text-async`)
    const link = (name: string) =>
      drawer(page).getByRole('link', { name, exact: true })
    await link('openai/gpt-6.1-terra').click({ timeout: 30_000 })
    await expect(page).toHaveURL(
      new RegExp(`${AI}/providers/openai\\?search=gpt-6.1-terra`),
    )
    await expect(rows(page)).toHaveCount(1)

    await page.goBack()
    await link('OpenAI production').click()
    await expect(page).toHaveURL(new RegExp(`${AI}/providers/openai$`))
    await expect(rows(page)).toHaveCount(2)

    await page.goBack()
    await link('Backend').click()
    await expect(drawer(page).getByLabel('Name')).toHaveValue('Backend')
    // Opened once: a reload shows the list alone.
    await expect(page).toHaveURL(new RegExp(`${BASE}/api-keys$`))
    await page.keyboard.press('Escape')
    await expect(drawer(page)).toHaveCount(0)
    await expect(page.getByText('Backend', { exact: true })).toBeVisible()
    expect(unansweredProductCalls(state)).toEqual([])
  })

  test('nothing that is gone, or that the member may not open', async ({
    page,
  }) => {
    const state = createAIState({ providers: [], keys: [] })
    await open(page, `${AI}?generationId=gen-text-async`, state)
    await expect(drawer(page).getByText('key-backend')).toBeVisible({
      timeout: 30_000,
    })
    await expect(
      drawer(page).getByText('openai', { exact: true }),
    ).toBeVisible()
    // The guardrail alone is still there.
    await expect(drawer(page).getByRole('link')).toHaveCount(1)

    // A deleted key opens nothing either.
    await page.goto(`${BASE}/api-keys?keyId=key-backend`, {
      waitUntil: 'domcontentloaded',
    })
    await expect(page).toHaveURL(new RegExp(`${BASE}/api-keys$`), {
      timeout: 30_000,
    })
    await expect(drawer(page)).toHaveCount(0)
  })

  for (const [error, name, path, extra] of [
    [
      'ai_guardrail_blocked',
      'Open guardrail',
      '/guardrails\\?guardrailId=no-secrets',
      { guardrailIds: ['customer-data', 'no-secrets'] },
    ],
    ['ai_data_policy_blocked', 'Open data policy', '/data-policy', {}],
    [
      'ai_provider_key_invalid',
      'Open provider settings',
      '/providers/anthropic/settings',
      {},
    ],
  ] as const) {
    test(`what fixes ${error}`, async ({ page }) => {
      const state = createAIState()
      Object.assign(
        state.generations.find(({ $id }) => $id === 'gen-text-failed')!,
        { error, ...extra },
      )
      await open(page, `${AI}?generationId=gen-text-failed`, state)
      await drawer(page).getByRole('link', { name }).click({ timeout: 30_000 })
      await expect(page).toHaveURL(new RegExp(`${AI}${path}$`))
    })
  }

  test('what refused one that is being created', async ({ page }) => {
    await open(page, `${AI}?create=text&model=openai/gpt-6.1-terra`)
    await page.route('**/v1/ai/generations/text/stream*', (route) =>
      route.request().method() === 'POST'
        ? route.fulfill({
            status: 403,
            contentType: 'application/json',
            headers: {
              'access-control-allow-origin':
                route.request().headers()['origin'] ?? '*',
              'access-control-allow-credentials': 'true',
            },
            json: {
              code: 403,
              type: 'ai_data_policy_blocked',
              message: 'The AI data policy does not allow this model.',
            },
          })
        : route.fallback(),
    )
    await drawer(page)
      .getByLabel('Message', { exact: true })
      .fill('Say hello.', { timeout: 30_000 })
    await drawer(page)
      .getByRole('button', { name: 'Create', exact: true })
      .click()
    await drawer(page).getByRole('link', { name: 'Open data policy' }).click()
    await expect(page).toHaveURL(new RegExp(`${AI}/data-policy$`))
    await expect(drawer(page)).toHaveCount(0)
  })
})

test('a picked guardrail opens, and the rest are a link away', async ({
  page,
}) => {
  await open(page, `${BASE}/functions/support-bot/settings/executions`)
  await page
    .getByRole('link', { name: 'No secrets' })
    .click({ timeout: 30_000 })
  await expect(page).toHaveURL(/\/ai\/guardrails\?guardrailId=no-secrets$/)
  await expect(drawer(page).getByLabel('Name')).toHaveValue('No secrets')

  await page.goBack()
  await page.getByRole('link', { name: 'Manage guardrails' }).click()
  await expect(page).toHaveURL(new RegExp(`${AI}/guardrails$`))
  await expect(rows(page)).toHaveCount(4)
})

const USERS = /^\/(project\/keys|functions|sites)$/

/** The requests for what has a guardrail. */
const usedByRequests = (state: AIState) =>
  sent(state, 'GET', USERS).filter(({ url }) =>
    queriesOf(url).some(({ attribute }) => attribute === 'guardrailIds'),
  )

test.describe('where a guardrail is used', () => {
  const NOT_USED = 'No API key, function or site uses this guardrail.'

  const openDeleteDialog = async (page: Page, name: string) => {
    await page.getByRole('button', { name: `Actions for ${name}` }).click()
    await page.getByRole('menuitem', { name: 'Delete' }).click()
    await expect(
      drawer(page).getByText('This action cannot be undone.'),
    ).toBeVisible()
  }

  test('links to each place, and is counted before it is deleted', async ({
    page,
  }) => {
    const state = createAIState()
    for (let index = 1; index <= 6; index++) {
      state.sites.push({
        ...state.sites[0],
        $id: `docs-${index}`,
        name: `Docs ${index}`,
        guardrailIds: ['customer-data', 'no-secrets'],
      })
    }
    await open(page, `${AI}/guardrails`, state)
    // Nothing is asked before a drawer opens, so nothing is claimed either.
    await page
      .getByRole('button', { name: 'Actions for No secrets' })
      .waitFor({ timeout: 30_000 })
    await openDeleteDialog(page, 'No secrets')
    await expect(drawer(page).getByText(/It is used by|uses this/)).toHaveCount(
      0,
    )
    await page.keyboard.press('Escape')
    await expect(drawer(page)).toHaveCount(0)
    expect(usedByRequests(state)).toEqual([])

    await page.getByText('No secrets', { exact: true }).click()
    const link = (name: string) =>
      drawer(page).getByRole('link', { name, exact: true })
    await expect(link('Backend')).toBeVisible()
    await expect(link('Docs 5')).toBeVisible()
    await expect(link('Docs 6')).toHaveCount(0)
    await expect(drawer(page).getByText('+1 more')).toBeVisible()
    expect(usedByRequests(state).map(({ url }) => queriesOf(url))).toEqual(
      Array(3).fill([
        {
          method: 'contains',
          attribute: 'guardrailIds',
          values: ['no-secrets'],
        },
        { method: 'limit', values: [5] },
      ]),
    )

    await page.keyboard.press('Escape')
    await expect(drawer(page)).toHaveCount(0)
    await openDeleteDialog(page, 'No secrets')
    await expect(
      drawer(page).getByText(
        'It is used by 1 API key, 1 function, and 6 sites.',
      ),
    ).toBeVisible()
    await page.keyboard.press('Escape')
    await expect(drawer(page)).toHaveCount(0)

    for (const [name, path] of [
      ['Docs 1', '/sites/docs-1/settings/build'],
      ['Support bot', '/functions/support-bot/settings/executions'],
      ['Backend', '/api-keys'],
    ]) {
      await page.goto(`${AI}/guardrails?guardrailId=no-secrets`, {
        waitUntil: 'domcontentloaded',
      })
      await link(name).click({ timeout: 30_000 })
      await expect(page).toHaveURL(new RegExp(`${BASE}${path}$`))
      await expect(
        page.getByRole('link', { name: 'No secrets', exact: true }),
      ).toBeVisible()
    }
  })

  test('follows a change made on the way', async ({ page }) => {
    await open(page, `${AI}/guardrails?guardrailId=no-secrets`)
    await drawer(page)
      .getByRole('link', { name: 'Support bot' })
      .click({ timeout: 30_000 })
    await page.getByRole('button', { name: 'Remove No secrets' }).click()
    await page
      .getByRole('button', { name: 'Update', exact: true })
      .last()
      .click()
    await expect(page.getByText('Function updated successfully')).toBeVisible()

    await page.goBack()
    await expect(
      drawer(page).getByRole('link', { name: 'Backend' }),
    ).toBeVisible()
    await expect(
      drawer(page).getByRole('link', { name: 'Support bot' }),
    ).toHaveCount(0)
  })

  test('says so when nothing uses it', async ({ page }) => {
    const state = await open(page, `${AI}/guardrails?guardrailId=order-numbers`)
    await expect(drawer(page).getByText(NOT_USED)).toBeVisible({
      timeout: 30_000,
    })
    await page.keyboard.press('Escape')
    await openDeleteDialog(page, 'Order numbers')
    await expect(drawer(page).getByText(NOT_USED)).toBeVisible()
    await page.keyboard.press('Escape')

    // A new guardrail has nowhere to be used yet.
    await page.getByRole('button', { name: 'Create guardrail' }).first().click()
    await expect(drawer(page).getByLabel('Name')).toBeVisible()
    await expect(drawer(page).getByText('Used by')).toHaveCount(0)
    expect(usedByRequests(state)).toHaveLength(3)
  })

  test('leaves out what fails to load, and never calls that unused', async ({
    page,
  }) => {
    const state = await open(page, AI)
    // As an API that doesn't know the filter yet.
    await page.route(/\/v1\/(functions|sites)\?/, (route) =>
      route.fulfill({
        status: 400,
        contentType: 'application/json',
        headers: {
          'access-control-allow-origin':
            route.request().headers()['origin'] ?? '*',
          'access-control-allow-credentials': 'true',
        },
        json: {
          code: 400,
          type: 'general_query_invalid',
          message: 'Invalid query: Attribute not found in schema: guardrailIds',
        },
      }),
    )
    const answered = (path: string) =>
      page.waitForResponse((response) =>
        new URL(response.url()).pathname.endsWith(path),
      )
    await page.goto(`${AI}/guardrails?guardrailId=no-secrets`, {
      waitUntil: 'domcontentloaded',
    })
    await expect(
      drawer(page).getByRole('link', { name: 'Backend' }),
    ).toBeVisible({ timeout: 30_000 })
    await expect(drawer(page).getByRole('link')).toHaveCount(1)
    await page.keyboard.press('Escape')
    await openDeleteDialog(page, 'No secrets')
    await expect(drawer(page).getByText('It is used by')).toHaveCount(0)

    const last = Promise.all(
      ['/project/keys', '/functions', '/sites'].map(answered),
    )
    await page.goto(`${AI}/guardrails?guardrailId=order-numbers`, {
      waitUntil: 'domcontentloaded',
    })
    await last
    await expect(drawer(page).getByLabel('Name')).toHaveValue('Order numbers')
    await expect(drawer(page).getByText(/Used by|uses this/)).toHaveCount(0)
    expect(unansweredProductCalls(state)).toEqual([])
  })

  test('names only what the member can read', async ({ page }) => {
    const state = createAIState()
    state.scopes = state.scopes.filter(
      (scope) => !scope.startsWith('functions'),
    )
    await open(page, `${AI}/guardrails?guardrailId=no-secrets`, state)
    await expect(
      drawer(page).getByRole('link', { name: 'Backend' }),
    ).toBeVisible({ timeout: 30_000 })
    await expect(drawer(page).getByRole('link')).toHaveCount(1)

    // A function they can't see may use it.
    await page.keyboard.press('Escape')
    const before = usedByRequests(state).length
    await page.getByText('Order numbers', { exact: true }).click()
    await expect(drawer(page).getByLabel('Name')).toHaveValue('Order numbers')
    await expect
      .poll(() => usedByRequests(state).length)
      .toBeGreaterThan(before + 1)
    await expect(drawer(page).getByText(/Used by|uses this/)).toHaveCount(0)
  })
})

for (const [name, change] of [
  ['the AI flag is off', { features: { ai: false } }],
  ['the member may not read generations', { scope: 'ai.generations.read' }],
] as const) {
  test(`no link to generations when ${name}`, async ({ page }) => {
    const state = createAIState()
    if ('scope' in change) {
      state.scopes = state.scopes.filter((item) => item !== change.scope)
    }
    await open(
      page,
      `${BASE}/api-keys`,
      state,
      'features' in change ? change.features : undefined,
    )
    await page
      .getByRole('button', { name: 'Actions', exact: true })
      .click({ timeout: 30_000 })
    await expect(page.getByRole('menuitem', { name: 'Update' })).toBeVisible()
    await expect(viewGenerations(page, 'menuitem')).toHaveCount(0)

    await page.goto(`${BASE}/usage/ai`, { waitUntil: 'domcontentloaded' })
    await expect(
      page.getByRole('heading', { name: 'Output tokens' }),
    ).toBeVisible({ timeout: 30_000 })
    await expect(page.getByText('57requests')).toBeVisible()
    await expect(viewGenerations(page)).toHaveCount(0)
  })
}

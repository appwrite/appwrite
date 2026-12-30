import type { Locator, Page } from '@playwright/test'
import { expect, test } from './fixtures'
import {
  createAIState,
  mockAIApi,
  PLAN,
  PROJECT,
  queriesOf,
  requestsSent as sent,
  unansweredProductCalls,
  type AIState,
} from './helpers/ai-api'

/** The sidebar's AI item, which also reads "New" for a while after launch. */
const AI_NAV_NAME = /^AI( New)?$/

/**
 * The AI product's Generations tab: the list of generations with its filters,
 * the details drawer, deleting, the create generation drawer of every type,
 * the links a provider's page opens it with, the plan gate, the feature flag,
 * the tabs and the Connect dialog's AI tab.
 *
 * The API is mocked at the network layer (`helpers/ai-api.ts`). Every
 * test seeds its own state and reads back what the Console sent.
 */

const AI = `/projects/${PROJECT.$id}/ai`
const GENERATIONS = `${AI}/generations`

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

/**
 * A generation's row, by the ID it shows. Rows open the details, so their role
 * is `button`, which the cells' own buttons share: hence the tag.
 */
const row = (page: Page, generationId: string) =>
  page.locator('tbody tr').filter({
    has: page.getByRole('button', { name: generationId, exact: true }),
  })

const detailsDrawer = (page: Page) =>
  page.getByRole('dialog').filter({ hasText: 'Generation details' })

const createDrawer = (page: Page) =>
  page.getByRole('dialog', { name: 'Create generation' })

/**
 * Waits for the list, then opens the create generation drawer from the
 * toolbar, on its Text type. The drawer drops focus two frames after it
 * opens, and a click waits for two steady frames: typing that follows the
 * click on the type keeps its focus.
 */
async function openCreateDrawer(page: Page): Promise<Locator> {
  await expect(row(page, 'gen-text-async')).toBeVisible({ timeout: 30_000 })
  await page.getByRole('button', { name: 'Create generation' }).click()
  const drawer = createDrawer(page)
  await expect(drawer).toBeVisible()
  await drawer.getByRole('tab', { name: 'Text' }).click()
  await expect(drawer.getByRole('tab', { name: 'Text' })).toHaveAttribute(
    'aria-selected',
    'true',
  )
  return drawer
}

test.describe('ai generations', () => {
  test('lists generations of every type with status, mode, usage and cost', async ({
    page,
  }) => {
    const state = await open(page, GENERATIONS)

    const streamed = row(page, 'gen-text-streamed')
    await expect(streamed).toBeVisible({ timeout: 30_000 })
    await expect(streamed).toContainText('Text')
    await expect(streamed).toContainText('appwrite/gpt-5.2')
    await expect(streamed).toContainText('Completed')
    await expect(streamed).toContainText('Streamed')
    await expect(streamed).toContainText('1.2K → 338 tokens')
    await expect(streamed).toContainText('$0.000412')

    const image = row(page, 'gen-image')
    await expect(image).toContainText('Image')
    await expect(image).toContainText('Sync')
    await expect(image).toContainText('18 → 1.1K tokens')
    await expect(image).toContainText('$0.0381')

    const speech = row(page, 'gen-speech')
    await expect(speech).toContainText('Speech')
    await expect(speech).toContainText('420 characters')

    const video = row(page, 'gen-video')
    await expect(video).toContainText('Video')
    await expect(video).toContainText('Async')
    await expect(video).toContainText('8s video')

    await expect(row(page, 'gen-video-processing')).toContainText('Processing')
    await expect(row(page, 'gen-text-async')).toContainText('Async')
    await expect(row(page, 'gen-text-failed')).toContainText('Failed')
    await expect(row(page, 'gen-text-canceled')).toContainText('Canceled')
    await expect(page.locator('tbody tr')).toHaveCount(8)

    // The plan keeps logs for seven days; without a plan the chip reads 30.
    await expect(
      page.getByRole('button', { name: 'Retention 7 days' }),
    ).toBeVisible()

    // Newest first, one page.
    const [list] = sent(state, 'GET', '/ai/generations')
    expect(queriesOf(list.url)).toEqual(
      expect.arrayContaining([
        { method: 'orderDesc', attribute: '$createdAt' },
        { method: 'limit', values: [25] },
      ]),
    )
    expect(unansweredProductCalls(state)).toEqual([])
  })

  test('filters by status through the Filters popover', async ({ page }) => {
    const state = await open(page, GENERATIONS)
    await expect(row(page, 'gen-text-async')).toBeVisible({ timeout: 30_000 })

    await page.getByRole('button', { name: 'Filters' }).click()
    // The form starts on the first column: its selects carry no label.
    const filters = page.getByRole('tabpanel', { name: 'Filters' })
    await filters.getByRole('combobox').first().click()
    await page.getByRole('option', { name: 'Status', exact: true }).click()
    await filters.getByRole('combobox').filter({ hasText: 'Select' }).click()
    await page.getByRole('option', { name: 'Failed', exact: true }).click()
    await filters.getByRole('button', { name: 'Add filter' }).click()

    await expect(row(page, 'gen-text-async')).toHaveCount(0)
    await expect(row(page, 'gen-text-failed')).toBeVisible()
    await expect(page.locator('tbody tr')).toHaveCount(1)
    const filtered = sent(state, 'GET', '/ai/generations').filter((request) =>
      queriesOf(request.url).some((query) => query.method === 'equal'),
    )
    expect(filtered.length).toBeGreaterThan(0)
    expect(queriesOf(filtered[0].url)).toContainEqual({
      method: 'equal',
      attribute: 'status',
      values: ['failed'],
    })

    await page.keyboard.press('Escape')
    await page.getByRole('button', { name: 'Clear filters' }).click()
    await expect(row(page, 'gen-text-async')).toBeVisible()
    await expect(page.locator('tbody tr')).toHaveCount(8)
    await expect(page).not.toHaveURL(/query=/)
  })

  test('opens the details of a generation from its row and from its link', async ({
    page,
  }) => {
    const state = await open(page, GENERATIONS)
    await expect(row(page, 'gen-text-async')).toBeVisible({ timeout: 30_000 })

    // An async text generation keeps its answer.
    await row(page, 'gen-text-async').getByText('openai/gpt-6.1-terra').click()
    const drawer = detailsDrawer(page)
    await expect(drawer).toBeVisible()
    await expect(page).toHaveURL(/[?&]generationId=gen-text-async(&|$)/)
    // Through the project's own provider, Appwrite doesn't know the cost.
    await expect(drawer).toContainText('CostBilled by your provider')
    await expect(drawer).toContainText(
      'The customer cannot sign in after changing their email address.',
    )
    // The drawer reads the generation itself: the list may hold less of it.
    await expect
      .poll(() => sent(state, 'GET', '/ai/generations/gen-text-async').length)
      .toBeGreaterThan(0)

    // The link opens the same drawer on a fresh load.
    await page.reload({ waitUntil: 'domcontentloaded' })
    await expect(drawer).toBeVisible({ timeout: 30_000 })
    await expect(drawer).toContainText('gen-text-async')
    await expect(drawer).toContainText(
      'The customer cannot sign in after changing their email address.',
    )

    // A failed one names the error and says what it means.
    await page.goto(`${GENERATIONS}?generationId=gen-text-failed`, {
      waitUntil: 'domcontentloaded',
    })
    await expect(drawer).toBeVisible({ timeout: 30_000 })
    await expect(drawer).toContainText('ai_provider_rate_limited')
    await expect(drawer).toContainText(
      'The provider rate limited the request. Try again later.',
    )

    // An image one points at the file it saved.
    await page.goto(`${GENERATIONS}?generationId=gen-image`, {
      waitUntil: 'domcontentloaded',
    })
    await expect(drawer).toBeVisible({ timeout: 30_000 })
    await expect(drawer.getByText('Bucket ID')).toBeVisible()
    await expect(
      drawer.getByRole('button', { name: 'generated', exact: true }),
    ).toBeVisible()
    await expect(drawer.getByText('File ID')).toBeVisible()
    await expect(
      drawer.getByRole('button', { name: 'file-paper-plane' }),
    ).toBeVisible()
  })

  test('deletes a generation from its details and from its row menu', async ({
    page,
  }) => {
    const state = await open(page, GENERATIONS)
    await expect(row(page, 'gen-speech')).toBeVisible({ timeout: 30_000 })

    // From the details drawer.
    await row(page, 'gen-speech').getByText('appwrite/gpt-4o-mini-tts').click()
    const drawer = detailsDrawer(page)
    await drawer.getByRole('button', { name: 'Delete' }).click()
    // Nothing is deleted until the dialog is confirmed.
    const confirm = page.getByRole('dialog', { name: 'Delete generation' })
    await expect(confirm).toBeVisible()
    expect(sent(state, 'DELETE', /^\/ai\/generations\//)).toHaveLength(0)
    await confirm.getByRole('button', { name: 'Delete' }).click()

    await expect(row(page, 'gen-speech')).toHaveCount(0)
    await expect(drawer).toHaveCount(0)
    await expect(page).not.toHaveURL(/generationId=/)
    expect(
      sent(state, 'DELETE', /^\/ai\/generations\//).map((r) => r.path),
    ).toEqual(['/ai/generations/gen-speech'])

    // From the row menu.
    await row(page, 'gen-image')
      .getByRole('button', { name: 'Actions' })
      .click()
    await page.getByRole('menuitem', { name: 'Delete' }).click()
    await expect(confirm).toBeVisible()
    await confirm.getByRole('button', { name: 'Delete' }).click()

    await expect(row(page, 'gen-image')).toHaveCount(0)
    expect(
      sent(state, 'DELETE', /^\/ai\/generations\//).map((r) => r.path),
    ).toEqual(['/ai/generations/gen-speech', '/ai/generations/gen-image'])
    await expect(page.locator('tbody tr')).toHaveCount(6)
  })

  test('deletes the selected generations in bulk', async ({ page }) => {
    const state = await open(page, GENERATIONS)
    await expect(row(page, 'gen-text-failed')).toBeVisible({ timeout: 30_000 })

    await row(page, 'gen-text-failed')
      .getByRole('checkbox', { name: 'Select row' })
      .click()
    await row(page, 'gen-text-canceled')
      .getByRole('checkbox', { name: 'Select row' })
      .click()
    await expect(
      page.getByRole('checkbox', { name: 'Select row', checked: true }),
    ).toHaveCount(2)

    await page.getByRole('button', { name: 'Delete', exact: true }).click()
    const confirm = page.getByRole('dialog', { name: 'Delete generations' })
    await expect(confirm).toBeVisible()
    expect(sent(state, 'DELETE', /^\/ai\/generations\//)).toHaveLength(0)
    await confirm.getByRole('button', { name: 'Delete' }).click()

    await expect(row(page, 'gen-text-failed')).toHaveCount(0)
    await expect(row(page, 'gen-text-canceled')).toHaveCount(0)
    await expect(page.locator('tbody tr')).toHaveCount(6)
    expect(
      sent(state, 'DELETE', /^\/ai\/generations\//)
        .map((r) => r.path)
        .sort(),
    ).toEqual([
      '/ai/generations/gen-text-canceled',
      '/ai/generations/gen-text-failed',
    ])
  })
})

test.describe('ai create generation', () => {
  test('streams a text generation and lists it', async ({ page }) => {
    const state = await open(page, GENERATIONS)
    const drawer = await openCreateDrawer(page)

    // The first model the providers list is filled in.
    await expect(drawer.getByLabel('Model')).toHaveValue('appwrite/gpt-5.2')
    await expect(
      drawer.getByRole('switch', { name: 'Stream the answer' }),
    ).toBeChecked()
    await expect(
      drawer.getByRole('button', { name: 'Create', exact: true }),
    ).toBeDisabled()
    await drawer
      .getByLabel('Message', { exact: true })
      .fill('Write a welcome note for a task app.')
    await drawer.getByRole('button', { name: 'Create', exact: true }).click()

    await expect(drawer.getByText(state.streamAnswer)).toBeVisible()
    await expect(drawer).toContainText('Completed')

    const streams = sent(state, 'POST', '/ai/generations/text/stream')
    expect(streams).toHaveLength(1)
    expect(streams[0].body).toEqual({
      model: 'appwrite/gpt-5.2',
      messages: [
        { role: 'user', content: 'Write a welcome note for a task app.' },
      ],
    })
    expect(streams[0].body).not.toHaveProperty('async')
    expect(streams[0].body).not.toHaveProperty('maxRepairs')
    expect(sent(state, 'POST', '/ai/generations/text')).toHaveLength(0)

    // The list is read again and has the new generation.
    await drawer
      .getByRole('button', { name: 'Close' })
      .filter({ hasText: 'Close' })
      .click()
    await expect(drawer).toHaveCount(0)
    const created = state.generations[0].$id
    await expect(row(page, created)).toContainText('Streamed')
    await expect(page.locator('tbody tr')).toHaveCount(9)
  })

  test('stops a stream before the model writes anything', async ({ page }) => {
    const state = await open(
      page,
      GENERATIONS,
      createAIState({ streamEnd: 'pending' }),
    )
    const drawer = await openCreateDrawer(page)
    await expect(drawer.getByLabel('Model')).toHaveValue('appwrite/gpt-5.2')
    await drawer.getByLabel('Message', { exact: true }).fill('Say hello.')

    const closed = page.waitForEvent('requestfailed', (request) =>
      request.url().endsWith('/ai/generations/text/stream'),
    )
    await drawer.getByRole('button', { name: 'Create', exact: true }).click()
    await expect(drawer).toContainText('Waiting for the model...')
    await drawer.getByRole('button', { name: 'Stop' }).click()

    // The connection is closed, and the form can be sent again.
    expect((await closed).failure()?.errorText).toBe('net::ERR_ABORTED')
    await expect(drawer).toContainText('the generation is logged as canceled')
    await expect(
      drawer.getByRole('button', { name: 'Create', exact: true }),
    ).toBeEnabled()
    expect(sent(state, 'POST', '/ai/generations/text/stream')).toHaveLength(1)
  })

  test('shows the error a stream ends with', async ({ page }) => {
    await open(page, GENERATIONS, createAIState({ streamEnd: 'error' }))
    const drawer = await openCreateDrawer(page)
    await expect(drawer.getByLabel('Model')).toHaveValue('appwrite/gpt-5.2')
    await drawer.getByLabel('Message', { exact: true }).fill('Say hello.')
    await drawer.getByRole('button', { name: 'Create', exact: true }).click()

    await expect(drawer).toContainText('ai_provider_unavailable')
    await expect(drawer.getByRole('button', { name: 'Stop' })).toHaveCount(0)
  })

  test('sends the tools of the form, with the one the model must call', async ({
    page,
  }) => {
    const state = await open(page, GENERATIONS)
    const drawer = await openCreateDrawer(page)
    await drawer
      .getByLabel('Message', { exact: true })
      .fill('What is the weather in Prague?')

    await drawer.getByRole('button', { name: 'Advanced' }).click()
    await drawer.getByRole('button', { name: 'Add tool', exact: true }).click()
    await drawer.getByPlaceholder('getWeather').fill('getWeather')
    await drawer
      .getByPlaceholder('What the tool does')
      .fill('Current weather in a city.')
    await drawer.getByRole('button', { name: 'City', exact: true }).click()
    await drawer.getByRole('switch', { name: 'Required' }).click()

    await drawer.getByRole('button', { name: 'Create', exact: true }).click()
    await expect
      .poll(() => sent(state, 'POST', '/ai/generations/text/stream').length)
      .toBe(1)
    const [request] = sent(state, 'POST', '/ai/generations/text/stream')
    expect(request.body).toMatchObject({
      tools: [
        {
          name: 'getWeather',
          description: 'Current weather in a city.',
          parameters: {
            type: 'object',
            properties: { city: { type: 'string' } },
            required: ['city'],
          },
        },
      ],
      toolChoice: 'required',
      toolName: 'getWeather',
    })
  })

  test('sends only the advanced params that were filled in', async ({
    page,
  }) => {
    const state = await open(page, GENERATIONS)
    const drawer = await openCreateDrawer(page)
    await expect(drawer.getByLabel('Model')).toHaveValue('appwrite/gpt-5.2')

    await drawer
      .getByLabel('System prompt')
      .fill('You answer in one short sentence.')
    await drawer.getByLabel('Message', { exact: true }).fill('Say hello.')
    await drawer.getByRole('switch', { name: 'Stream the answer' }).click()
    await expect(
      drawer.getByRole('switch', { name: 'Stream the answer' }),
    ).not.toBeChecked()

    await drawer.getByRole('button', { name: 'Advanced' }).click()
    await drawer.getByLabel('Temperature').fill('0.5')
    await drawer.getByLabel('Stop sequences').fill('END')
    await drawer.getByLabel('Stop sequences').press('Enter')
    await expect(
      drawer.getByRole('button', { name: 'Remove END' }),
    ).toBeVisible()

    await drawer.getByRole('button', { name: 'Create', exact: true }).click()
    await expect(drawer.getByText(state.streamAnswer)).toBeVisible()

    const requests = sent(state, 'POST', '/ai/generations/text')
    expect(requests).toHaveLength(1)
    // Exactly these: a field left empty is a param that is not sent.
    expect(requests[0].body).toEqual({
      model: 'appwrite/gpt-5.2',
      messages: [
        { role: 'system', content: 'You answer in one short sentence.' },
        { role: 'user', content: 'Say hello.' },
      ],
      temperature: 0.5,
      stop: ['END'],
    })
    expect(sent(state, 'POST', '/ai/generations/text/stream')).toHaveLength(0)
  })

  test('creates an image into a bucket with a free-text size', async ({
    page,
  }) => {
    const state = createAIState()
    // With one bucket there is nothing to choose: a second one leaves it open.
    state.buckets = [
      ...state.buckets,
      { ...state.buckets[0], $id: 'uploads', name: 'Uploads' },
    ]
    await open(page, GENERATIONS, state)
    const drawer = await openCreateDrawer(page)

    await drawer.getByRole('tab', { name: 'Image' }).click()
    await expect(drawer.getByLabel('Model')).toHaveValue('appwrite/gpt-image-2')
    await drawer.getByLabel('Prompt').fill('A paper plane over a city at dusk')
    // Not one of the suggested sizes: the field takes any value.
    await drawer.getByLabel('Size').fill('1792x1024')

    // Without a bucket the generation can't be created.
    const create = drawer.getByRole('button', { name: 'Create', exact: true })
    await expect(create).toBeDisabled()
    await drawer.getByLabel('Save to bucket').click()
    await page.getByRole('option', { name: /Generated media/ }).click()
    await expect(create).toBeEnabled()
    await create.click()

    await expect(drawer).toContainText('Completed')
    const requests = sent(state, 'POST', '/ai/generations/image')
    expect(requests).toHaveLength(1)
    expect(requests[0].body).toEqual({
      model: 'appwrite/gpt-image-2',
      prompt: 'A paper plane over a city at dusk',
      bucketId: 'generated',
      size: '1792x1024',
    })
  })

  test('creates a video, which always runs in the background', async ({
    page,
  }) => {
    const state = await open(page, GENERATIONS)
    const drawer = await openCreateDrawer(page)

    // Text and image offer the switch; a video has none.
    await expect(
      drawer.getByRole('switch', { name: 'Run in the background' }),
    ).toBeVisible()
    await drawer.getByRole('tab', { name: 'Video' }).click()
    await expect(
      drawer.getByRole('switch', { name: 'Run in the background' }),
    ).toHaveCount(0)
    await expect(drawer.getByRole('switch')).toHaveCount(0)
    await expect(
      drawer.getByText('Videos always run in the background.'),
    ).toBeVisible()

    await expect(drawer.getByLabel('Model')).toHaveValue('appwrite/sora-2')
    await drawer
      .getByLabel('Prompt')
      .fill('A paper plane gliding over rooftops')
    // The only bucket is picked on its own.
    await expect(drawer.getByLabel('Save to bucket')).toContainText(
      'Generated media',
    )
    await drawer.getByRole('button', { name: 'Create', exact: true }).click()

    await expect(
      drawer.getByText(
        'The generation runs in the background. Open its details to see how it ends.',
      ),
    ).toBeVisible()
    await expect(drawer).toContainText('Processing')
    const requests = sent(state, 'POST', '/ai/generations/video')
    expect(requests).toHaveLength(1)
    expect(requests[0].body).toEqual({
      model: 'appwrite/sora-2',
      prompt: 'A paper plane gliding over rooftops',
      bucketId: 'generated',
    })
  })

  test('each type suggests its own models from the API, and says when there are none', async ({
    page,
  }) => {
    const state = createAIState()
    // No provider of the project lists a video model.
    state.models.appwrite = state.models.appwrite.filter(
      (model) => model.$id !== 'sora-2',
    )
    await open(page, GENERATIONS, state)
    const drawer = await openCreateDrawer(page)
    const model = drawer.getByLabel('Model')

    await expect(model).toHaveValue('appwrite/gpt-5.2')
    await drawer.getByRole('tab', { name: 'Speech' }).click()
    await expect(model).toHaveValue('appwrite/gpt-4o-mini-tts')
    const typed = (type: string) =>
      sent(state, 'GET', '/ai/providers/appwrite/models').some((request) =>
        queriesOf(request.url).some(
          (query) =>
            query.method === 'contains' &&
            query.attribute === 'types' &&
            query.values?.[0] === type,
        ),
      )
    expect(typed('text')).toBe(true)
    expect(typed('speech')).toBe(true)

    await drawer.getByRole('tab', { name: 'Video' }).click()
    await expect(
      drawer.getByText('No provider of this project lists a video model.'),
    ).toBeVisible()
    await expect(model).toHaveValue('')
    await expect(
      drawer.getByRole('link', { name: 'Add provider' }),
    ).toHaveAttribute('href', `${AI}/providers/create`)
    // The model can still be typed.
    await model.fill('openrouter/google/veo-3.1')
    await expect(model).toHaveValue('openrouter/google/veo-3.1')
    expect(unansweredProductCalls(state)).toEqual([])
  })

  test('says when the models could not be listed, rather than that there are none', async ({
    page,
  }) => {
    const state = createAIState()
    for (const provider of state.providers) {
      state.brokenProviders.add(provider.$id)
    }
    await open(page, GENERATIONS, state)
    const drawer = await openCreateDrawer(page)

    await expect(
      drawer.getByText(
        'The models could not be listed. You can still type one.',
      ),
    ).toBeVisible()
    await expect(
      drawer.getByText('No provider of this project lists a text model.'),
    ).toHaveCount(0)
    await expect(drawer.getByLabel('Model')).toHaveValue('')
  })

  test('opens prefilled from a provider link and cleans the URL', async ({
    page,
  }) => {
    const state = await open(
      page,
      `${GENERATIONS}?create=text&model=anthropic/claude-sonnet-5-5`,
    )

    const drawer = createDrawer(page)
    await expect(drawer).toBeVisible({ timeout: 30_000 })
    await expect(drawer.getByLabel('Model')).toHaveValue(
      'anthropic/claude-sonnet-5-5',
    )
    await expect(drawer.getByRole('tab', { name: 'Text' })).toHaveAttribute(
      'aria-selected',
      'true',
    )
    await expect(page).toHaveURL(
      (url) =>
        url.pathname === GENERATIONS &&
        !url.searchParams.has('create') &&
        !url.searchParams.has('model'),
    )

    // A provider instead of a model: its first model is filled in.
    await page.goto(`${GENERATIONS}?create=text&provider=openai`, {
      waitUntil: 'domcontentloaded',
    })
    await expect(drawer).toBeVisible({ timeout: 30_000 })
    await expect(drawer.getByLabel('Model')).toHaveValue('openai/gpt-6.1-terra')
    await expect(page).toHaveURL(
      (url) =>
        url.pathname === GENERATIONS &&
        !url.searchParams.has('create') &&
        !url.searchParams.has('provider'),
    )
    expect(
      sent(state, 'GET', '/ai/providers/openai/models').length,
    ).toBeGreaterThan(0)
  })
})

test.describe('ai availability', () => {
  test('a plan without AI shows the upgrade curtain and asks for nothing', async ({
    page,
  }) => {
    const state = createAIState()
    state.plan = { ...PLAN, supportsAI: false }
    await open(page, AI, state)

    await expect(page.getByText('AI is not part of your plan')).toBeVisible({
      timeout: 30_000,
    })
    await expect(
      page.getByText(
        'Upgrade your plan to generate with AI models and bring your own providers.',
      ),
    ).toBeVisible()
    await expect(
      page.getByRole('main').getByRole('button', { name: 'Connect' }),
    ).toBeDisabled()

    expect(
      state.requests.filter((request) => request.path.startsWith('/ai/')),
    ).toEqual([])
  })

  test('a plan that fails to load shows the error with a retry, not the upgrade curtain', async ({
    page,
  }) => {
    const state = createAIState({ planFails: true })
    await open(page, GENERATIONS, state)

    await expect(page.getByText('Failed to load your plan')).toBeVisible({
      timeout: 30_000,
    })
    await expect(page.getByText('AI is not part of your plan')).toHaveCount(0)
    expect(
      state.requests.filter((request) => request.path.startsWith('/ai/')),
    ).toEqual([])

    // Once the plan can be read, the page loads.
    state.planFails = false
    await page.getByRole('button', { name: 'Try again' }).click()
    await expect(row(page, 'gen-text-async')).toBeVisible({ timeout: 30_000 })
    await expect(page.getByText('Failed to load your plan')).toHaveCount(0)
  })

  test('a member with only the providers scope sees only the tabs and cards they can use', async ({
    page,
  }) => {
    const state = createAIState()
    state.scopes = state.scopes.filter(
      (scope) =>
        !scope.startsWith('ai.') && !scope.startsWith('project.policies.'),
    )
    state.scopes.push('ai.providers.read')
    await open(page, AI, state)

    // The overview shows only what they can read.
    const tabs = page.getByRole('main').getByRole('tablist').first()
    await expect(tabs.getByRole('tab')).toHaveText(
      ['Overview', 'Providers', 'Router'],
      { timeout: 30_000 },
    )
    await expect(page.getByText('OpenAI production')).toBeVisible()
    await expect(page.getByText('Recent generations')).toHaveCount(0)
    await expect(
      page.getByRole('heading', { name: 'Guardrails', exact: true }),
    ).toHaveCount(0)

    // The sidebar item leads to the same tab.
    const nav = page.getByRole('navigation', { name: 'Main navigation' })
    await expect(nav.getByRole('link', { name: AI_NAV_NAME })).toBeVisible()

    // A link to a tab they can't open lands on the overview.
    for (const path of [GENERATIONS, `${AI}/guardrails`, `${AI}/data-policy`]) {
      await page.goto(path, { waitUntil: 'domcontentloaded' })
      await expect(page).toHaveURL((url) => url.pathname === AI, {
        timeout: 30_000,
      })
    }

    expect(sent(state, 'GET', '/ai/generations')).toEqual([])
    expect(sent(state, 'GET', '/ai/guardrails')).toEqual([])
  })

  test('with the ai flag off every route redirects and the sidebar has no AI', async ({
    page,
  }) => {
    const state = await open(page, AI, createAIState(), { ai: false })

    const nav = page.getByRole('navigation', { name: 'Main navigation' })
    await expect(
      nav.getByRole('link', { name: 'Storage', exact: true }),
    ).toBeVisible({ timeout: 30_000 })
    await expect(page).toHaveURL((url) => !url.pathname.includes('/ai'))
    await expect(nav.getByRole('link', { name: AI_NAV_NAME })).toHaveCount(0)

    // The flag guards the pages under it too.
    await page.goto(`${AI}/providers/openai`, { waitUntil: 'domcontentloaded' })
    await expect(
      nav.getByRole('link', { name: 'Storage', exact: true }),
    ).toBeVisible({ timeout: 30_000 })
    await expect(page).toHaveURL((url) => !url.pathname.includes('/ai'))
    expect(
      state.requests.filter((request) => request.path.startsWith('/ai/')),
    ).toEqual([])
  })

  test('the sidebar has one AI item, and its tabs lead to every page', async ({
    page,
  }) => {
    await open(page, AI)

    const nav = page.getByRole('navigation', { name: 'Main navigation' })
    const group = (label: string) =>
      nav.locator('div').filter({ has: page.getByText(label, { exact: true }) })
    const item = group('Build').getByRole('link', { name: AI_NAV_NAME })
    await expect(item).toBeVisible({ timeout: 30_000 })
    await expect(nav.getByRole('link', { name: AI_NAV_NAME })).toHaveCount(1)

    const tabs = page.getByRole('main').getByRole('tablist').first()
    await expect(tabs.getByRole('tab')).toHaveText([
      'Overview',
      'Generations',
      'Providers',
      'Guardrails',
      'Router',
      'Data policy',
    ])
    await expect(tabs.getByRole('tab', { name: 'Overview' })).toHaveAttribute(
      'aria-selected',
      'true',
    )

    for (const [name, path] of [
      ['Generations', GENERATIONS],
      ['Providers', `${AI}/providers`],
      ['Guardrails', `${AI}/guardrails`],
      ['Router', `${AI}/router`],
      ['Data policy', `${AI}/data-policy`],
      ['Overview', AI],
    ]) {
      await tabs.getByRole('tab', { name }).click()
      await expect(page).toHaveURL((url) => url.pathname === path)
      await expect(tabs.getByRole('tab', { name })).toHaveAttribute(
        'aria-selected',
        'true',
      )
      await expect(
        page.getByRole('heading', { name: 'AI', exact: true, level: 1 }),
      ).toBeVisible()
    }
  })

  test('the empty state creates a generation or opens Connect on its AI tab', async ({
    page,
  }) => {
    const state = createAIState()
    state.generations = []
    await open(page, GENERATIONS, state)

    const heading = page.getByRole('heading', { name: 'Generate with AI' })
    await expect(heading).toBeVisible({ timeout: 30_000 })
    // The provider step leads to the wizard that adds one.
    await expect(
      page.getByRole('link', { name: /Bring your own provider/ }),
    ).toHaveAttribute('href', `${AI}/providers/create`)
    const actions = heading.locator('..')
    await expect(
      actions.getByRole('button', { name: 'Create generation' }),
    ).toBeEnabled()
    await actions.getByRole('button', { name: 'Connect' }).click()

    const dialog = page.getByRole('dialog', { name: 'Connect to your project' })
    await expect(
      dialog.getByRole('tab', { name: 'AI', exact: true }),
    ).toHaveAttribute('aria-selected', 'true')
    // The Appwrite SDK opens on Node.js, its streaming sample first.
    await expect(dialog.getByLabel('SDK / Tool', { exact: true })).toHaveText(
      'Appwrite SDK',
    )
    await expect(dialog.getByLabel('Language', { exact: true })).toHaveText(
      'Node.js',
    )
    await expect(dialog.getByText('npm install node-appwrite')).toBeVisible()
    await expect(
      dialog.getByRole('tab', { name: 'Streaming', exact: true }),
    ).toHaveAttribute('aria-selected', 'true')
    await expect(dialog).toContainText('ai.createTextGenerationStream({')

    // Each language has its install step and both samples.
    await dialog.getByLabel('Language', { exact: true }).click()
    await page.getByRole('option', { name: /Python$/ }).click()
    await expect(dialog.getByText('pip install appwrite')).toBeVisible()
    await expect(dialog).toContainText('ai.create_text_generation_stream(')
    await dialog.getByRole('tab', { name: 'Non-streaming' }).click()
    await expect(dialog).toContainText('ai.create_text_generation(')

    // A tool is set up with the project's OpenAI-compatible base URL.
    await dialog.getByLabel('SDK / Tool', { exact: true }).click()
    await page.getByRole('option', { name: 'Zed' }).click()
    await expect(dialog.getByLabel('Language', { exact: true })).toHaveCount(0)
    const baseUrl = new RegExp(
      `"api_url": "[^"]+/v1/ai/projects/${PROJECT.$id}/openai"`,
    )
    await expect(dialog).toContainText(baseUrl)
    await expect(dialog).toContainText('"name": "appwrite/gpt-5.2"')
    await expect(dialog).toContainText('~/.config/zed/settings.json')

    // The snippet follows the model that is typed.
    await dialog
      .getByRole('combobox', { name: 'Model' })
      .fill('openai/gpt-6.1-terra')
    await expect(dialog).toContainText('"name": "openai/gpt-6.1-terra"')
    await expect(dialog).toContainText(baseUrl)
  })
})

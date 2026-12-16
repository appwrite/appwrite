import type { Page } from '@playwright/test'
import { expect, test } from './fixtures'
import {
  createAIGatewayState,
  mockAIGatewayApi,
  PLAN,
  PROJECT,
  queriesOf,
  requestsSent as sent,
  unansweredProductCalls,
  type AIGatewayState,
} from './helpers/ai-gateway-api'

/**
 * The Gateway pages: the providers list, the wizard that adds a provider with
 * your own key, a provider's models and settings, the AI data policy, the
 * tabs that are not built yet, the plan gate and the feature flag.
 *
 * The API is mocked at the network layer (`helpers/ai-gateway-api.ts`). Every
 * test seeds its own state and reads back what the Console sent.
 */

const PROJECT_PATH = `/projects/${PROJECT.$id}`
const GATEWAY = `${PROJECT_PATH}/gateway`
const POLICY = '/project/policies/ai-data'

async function open(
  page: Page,
  path: string,
  state: AIGatewayState = createAIGatewayState(),
  features?: Record<string, boolean>,
) {
  await mockAIGatewayApi(
    page,
    String(test.info().project.use.baseURL),
    state,
    features,
  )
  await page.goto(path, { waitUntil: 'domcontentloaded' })
  return state
}

/** A project that added no provider yet: it has `appwrite` alone. */
function freshProject(): AIGatewayState {
  const state = createAIGatewayState()
  state.providers = state.providers.slice(0, 1)
  return state
}

/** A row of a providers or models table, by the ID it shows. */
const row = (page: Page, id: string) =>
  page.getByRole('row').filter({
    has: page.getByRole('button', { name: id, exact: true }),
  })

/** A card of a settings page, by its title: the title sits in the card's header. */
const card = (page: Page, title: string) =>
  page
    .getByRole('heading', { name: title, exact: true, level: 3 })
    .locator('../..')

/**
 * Picks a type of provider on the wizard's first step. The wizard then moves
 * focus to the first field of the form, one frame after the step renders:
 * typing starts once it has, or the text would follow the focus there.
 */
async function pickProviderType(page: Page, name: string) {
  await expect(page.getByRole('heading', { name: 'Add provider' })).toBeVisible(
    { timeout: 30_000 },
  )
  await page
    .getByRole('button')
    .filter({ has: page.getByText(name, { exact: true }) })
    .click()
  await expect(
    page.getByRole('heading', { name: `Add ${name} provider` }),
  ).toBeVisible()
  await expect(page.getByLabel('Name')).toBeFocused()
}

const createButton = (page: Page) =>
  page.getByRole('button', { name: 'Create', exact: true })

test.describe('gateway providers', () => {
  test('lists the built-in provider first, then own providers with their terms', async ({
    page,
  }) => {
    const state = createAIGatewayState()
    // A policy that refuses retention blocks a provider that keeps data.
    state.policy.retention = false
    await open(page, GATEWAY, state)

    const appwrite = page.getByRole('row').nth(1)
    await expect(appwrite).toContainText('Built in', { timeout: 30_000 })
    await expect(appwrite).toContainText('appwrite')
    await expect(appwrite).toContainText('Per model')
    await expect(page.getByRole('row')).toHaveCount(6)

    const openai = row(page, 'openai')
    await expect(openai).toContainText('OpenAI production')
    await expect(openai).toContainText('Keeps data')
    await expect(openai).toContainText('No training')
    await expect(openai).toContainText('US')
    await expect(openai).toContainText('sk-pro…9f2c')
    await expect(openai).toContainText('Blocked by data policy')

    const anthropic = row(page, 'anthropic')
    await expect(anthropic).toContainText('No retention')
    await expect(anthropic).toContainText('sk-ant…f3a9')
    await expect(anthropic).toContainText('Enabled')
    await expect(anthropic).not.toContainText('Blocked by data policy')

    const openrouter = row(page, 'openrouter')
    await expect(openrouter).toContainText('May train')
    await expect(openrouter).toContainText('Region not declared')
    await expect(openrouter).toContainText('Disabled')

    const custom = row(page, 'eu-cluster')
    await expect(custom).toContainText('Custom')
    await expect(custom).toContainText('EU')
    await expect(custom).toContainText('dp-liv…0c4e')

    expect(sent(state, 'GET', '/gateway/providers').length).toBeGreaterThan(0)
    expect(sent(state, 'GET', POLICY).length).toBeGreaterThan(0)
    expect(unansweredProductCalls(state)).toEqual([])
  })

  test('a project with only Appwrite offers to bring its own key', async ({
    page,
  }) => {
    await open(page, GATEWAY, freshProject())

    await expect(page.getByText('Bring your own key (BYOK)')).toBeVisible({
      timeout: 30_000,
    })
    await expect(page.getByRole('row')).toHaveCount(2)
    // The toolbar's action, and the one of the empty state under the table.
    const add = page
      .getByRole('main')
      .getByRole('link', { name: 'Add provider' })
    await expect(add).toHaveCount(2)
    await add.last().click()

    await expect(page).toHaveURL(new RegExp(`${GATEWAY}/providers/create$`))
    await expect(
      page.getByRole('heading', { name: 'Add provider' }),
    ).toBeVisible()
  })

  test('the Appwrite provider has no settings and no row menu', async ({
    page,
  }) => {
    await open(page, GATEWAY)

    await expect(
      row(page, 'openai').getByRole('button', {
        name: 'Actions for OpenAI production',
      }),
    ).toBeVisible({ timeout: 30_000 })
    await expect(row(page, 'appwrite').getByRole('button')).toHaveCount(1)
    await expect(
      page.getByRole('button', { name: 'Actions for Appwrite' }),
    ).toHaveCount(0)

    await row(page, 'appwrite').getByRole('link', { name: 'Appwrite' }).click()
    await expect(row(page, 'appwrite/gpt-5.2')).toBeVisible()
    await expect(page.getByRole('tab', { name: 'Models' })).toHaveAttribute(
      'aria-selected',
      'true',
    )
    await expect(page.getByRole('tab', { name: 'Settings' })).toHaveCount(0)

    // Its settings address leads back to its models.
    await page.goto(`${GATEWAY}/providers/appwrite/settings`, {
      waitUntil: 'domcontentloaded',
    })
    await expect(row(page, 'appwrite/gpt-5.2')).toBeVisible({ timeout: 30_000 })
    await expect(page).toHaveURL(new RegExp(`${GATEWAY}/providers/appwrite$`))
  })
})

test.describe('gateway add provider', () => {
  test('adds an OpenAI provider, tests it and limits its models', async ({
    page,
  }) => {
    const state = await open(page, `${GATEWAY}/providers/create`)
    await pickProviderType(page, 'OpenAI')

    // A provider starts enabled: the form has nothing to turn it on with.
    await expect(page.getByRole('switch')).toHaveCount(0)
    await expect(page.getByRole('checkbox')).toHaveCount(0)
    await expect(page.getByText('Enabled')).toHaveCount(0)
    // Data terms wait under "Advanced".
    await expect(page.getByText('Provider may keep request data')).toHaveCount(
      0,
    )
    await page.getByRole('button', { name: 'Advanced' }).click()
    await expect(
      page.getByRole('switch', { name: 'Provider may keep request data' }),
    ).toBeChecked()
    await expect(
      page.getByRole('switch', { name: 'Provider may train on request data' }),
    ).toBeChecked()
    await expect(page.getByRole('switch')).toHaveCount(2)

    // `openai` is taken, so the next free ID is suggested.
    await expect(page.getByLabel('Name')).toHaveValue('OpenAI')
    await page.getByLabel('Name').fill('OpenAI staging')
    await page.getByText('openai-2', { exact: true }).click()
    await page.getByLabel('Provider ID').fill('openai-staging')
    await expect(createButton(page)).toBeDisabled()
    await page.getByLabel('API key').fill('sk-proj-staging-4f2a')
    await createButton(page).click()

    await expect(
      page.getByRole('heading', { name: 'Test and allow models' }),
    ).toBeVisible()
    const creates = sent(state, 'POST', /^\/gateway\/providers\//)
    expect(creates).toHaveLength(1)
    expect(creates[0].path).toBe('/gateway/providers/openai')
    expect(creates[0].body).toEqual({
      providerId: 'openai-staging',
      name: 'OpenAI staging',
      apiKey: 'sk-proj-staging-4f2a',
      retention: true,
      training: true,
    })
    expect(creates[0].body).not.toHaveProperty('enabled')
    expect(creates[0].body).not.toHaveProperty('models')

    // The stored key is tried at once.
    await expect(
      page.getByText('Connection works. 3 models available'),
    ).toBeVisible()
    await expect(page.getByText('3 models offered')).toBeVisible()

    // One pattern typed by hand, then one model from the provider's list.
    // The step puts focus in the field first, as the form before it did.
    const allowed = page.getByLabel('Allowed models')
    await expect(allowed).toBeFocused()
    await allowed.fill('gpt-6-*')
    await allowed.press('Enter')
    await expect(
      page.getByRole('button', { name: 'Remove gpt-6-*' }),
    ).toBeVisible()
    await page.getByLabel("Add from the provider's models").click()
    await page.getByRole('option', { name: 'gpt-6.1-sol' }).click()
    await expect(
      page.getByRole('button', { name: 'Remove gpt-6.1-sol' }),
    ).toBeVisible()
    expect(sent(state, 'PATCH', /^\/gateway\/providers\//)).toHaveLength(0)

    await page.getByRole('button', { name: 'Done' }).click()
    await expect(page).toHaveURL(
      new RegExp(`${GATEWAY}/providers/openai-staging$`),
    )
    const updates = sent(state, 'PATCH', /^\/gateway\/providers\//)
    expect(updates).toHaveLength(1)
    expect(updates[0].path).toBe('/gateway/providers/openai/openai-staging')
    expect(updates[0].body).toEqual({ models: ['gpt-6-*', 'gpt-6.1-sol'] })

    // Its page lists what the allowed models take in.
    await expect(row(page, 'openai-staging/gpt-6.1-sol')).toBeVisible()
    await expect(row(page, 'openai-staging/gpt-6-luna')).toBeVisible()
    await expect(row(page, 'openai-staging/gpt-6.1-terra')).toHaveCount(0)
    expect(unansweredProductCalls(state)).toEqual([])
  })

  test('shows why a key was rejected and refuses a reserved ID', async ({
    page,
  }) => {
    const state = await open(
      page,
      `${GATEWAY}/providers/create`,
      freshProject(),
    )
    await pickProviderType(page, 'OpenAI')

    // The mocked provider turns down a key that has "bad" in it.
    await page.getByLabel('API key').fill('sk-bad-key')
    await createButton(page).click()

    const alert = page.getByRole('alert')
    await expect(alert).toContainText('gateway_provider_key_invalid')
    await expect(alert).toContainText(
      'The provider rejected the API key. Check the key and update the provider.',
    )
    await expect(
      page.getByRole('heading', { name: 'Add OpenAI provider' }),
    ).toBeVisible()
    await expect(page.getByLabel('API key')).toHaveValue('sk-bad-key')
    expect(state.providers).toHaveLength(1)

    // `appwrite` names the built-in provider: the API is not even asked.
    await page.getByText('openai', { exact: true }).click()
    await page.getByLabel('Provider ID').fill('appwrite')
    await expect(
      page.getByText('This ID is reserved by Appwrite. Choose another one.'),
    ).toBeVisible()
    await page.getByLabel('API key').fill('sk-proj-fine-key-91c2')
    await expect(createButton(page)).toBeDisabled()

    const creates = sent(state, 'POST', /^\/gateway\/providers\//)
    expect(creates.map((request) => request.body?.providerId)).toEqual([
      'openai',
    ])
  })

  test('reads a model count past the limit of the server as 5000+', async ({
    page,
  }) => {
    const state = freshProject()
    state.modelTotals = { openai: 5000 }
    await open(page, `${GATEWAY}/providers/create`, state)
    await pickProviderType(page, 'OpenAI')

    await page.getByLabel('API key').fill('sk-proj-many-models-0a1b')
    await createButton(page).click()

    await expect(
      page.getByText('Connection works. 5000+ models available'),
    ).toBeVisible()
    await expect(page.getByText('5000+ models offered')).toBeVisible()
  })

  test('a failing connection test offers to update the key and runs again', async ({
    page,
  }) => {
    const state = freshProject()
    // The provider about to be created fails to list its models.
    state.brokenProviders.add('openai')
    await open(page, `${GATEWAY}/providers/create`, state)
    await pickProviderType(page, 'OpenAI')

    await page.getByLabel('API key').fill('sk-proj-revoked-33aa')
    await createButton(page).click()

    await expect(
      page.getByRole('heading', { name: 'Test and allow models' }),
    ).toBeVisible()
    await expect(page.getByText('gateway_provider_key_invalid')).toBeVisible()
    await expect(
      page.getByText(
        'The provider rejected the API key. Check the key and update the provider.',
      ),
    ).toBeVisible()
    await expect(
      page.getByText(
        "The provider's models could not be listed. Type model names to add them.",
      ),
    ).toBeVisible()

    await page.getByRole('button', { name: 'Update key' }).click()
    await page.getByLabel('New API key').fill('sk-proj-working-77ff')
    await page.getByRole('button', { name: 'Update', exact: true }).click()

    // The new key is tried at once: the mocked `openai` lists two models.
    await expect(
      page.getByText('Connection works. 2 models available'),
    ).toBeVisible()
    await expect(page.getByLabel('New API key')).toHaveCount(0)
    await expect(page.getByRole('button', { name: 'Update key' })).toHaveCount(
      0,
    )
    const updates = sent(state, 'PATCH', /^\/gateway\/providers\//)
    expect(updates).toHaveLength(1)
    expect(updates[0].path).toBe('/gateway/providers/openai/openai')
    expect(updates[0].body).toEqual({ apiKey: 'sk-proj-working-77ff' })
  })

  test('a custom provider needs an endpoint and sends its data terms', async ({
    page,
  }) => {
    const state = await open(
      page,
      `${GATEWAY}/providers/create`,
      freshProject(),
    )
    await pickProviderType(page, 'Custom')

    await page.getByLabel('API key').fill('dp-live-key-5e6f')
    await expect(page.getByLabel('Endpoint')).toHaveValue('')
    await expect(createButton(page)).toBeDisabled()
    await page.getByLabel('Endpoint').fill('https://llm.example.com/v1')
    await expect(createButton(page)).toBeEnabled()

    await page.getByRole('button', { name: 'Advanced' }).click()
    await page
      .getByRole('switch', { name: 'Provider may keep request data' })
      .click()
    await page.getByLabel('Region').click()
    await page.getByRole('option', { name: 'European Union (EU)' }).click()
    await createButton(page).click()

    await expect(
      page.getByRole('heading', { name: 'Test and allow models' }),
    ).toBeVisible()
    const creates = sent(state, 'POST', /^\/gateway\/providers\//)
    expect(creates).toHaveLength(1)
    expect(creates[0].path).toBe('/gateway/providers/custom')
    expect(creates[0].body).toEqual({
      providerId: 'custom',
      name: 'Custom',
      apiKey: 'dp-live-key-5e6f',
      endpoint: 'https://llm.example.com/v1',
      retention: false,
      training: true,
      region: 'eu',
    })
  })
})

test.describe('gateway provider page', () => {
  test('lists and searches models, shows one, and creates a generation with it', async ({
    page,
  }) => {
    const state = await open(page, `${GATEWAY}/providers/anthropic`)

    const sonnet = row(page, 'anthropic/claude-sonnet-5-5')
    const haiku = row(page, 'anthropic/claude-haiku-5-5')
    await expect(sonnet).toBeVisible({ timeout: 30_000 })
    await expect(sonnet).toContainText('500K')
    await expect(sonnet).toContainText('64K')
    await expect(sonnet).toContainText('No retention')
    await expect(sonnet).toContainText('Available')
    await expect(haiku).toBeVisible()
    await expect(page.getByRole('tab', { name: 'Settings' })).toBeVisible()

    // The search goes to the API.
    await page.getByPlaceholder('Search models...').fill('haiku')
    await expect(sonnet).toHaveCount(0)
    await expect(haiku).toBeVisible()
    await expect(page).toHaveURL(/[?&]search=haiku(&|$)/)
    const searches = sent(
      state,
      'GET',
      '/gateway/providers/anthropic/models',
    ).filter((request) =>
      queriesOf(request.url).some((query) => query.method === 'contains'),
    )
    expect(searches.length).toBeGreaterThan(0)
    expect(queriesOf(searches[0].url)).toContainEqual({
      method: 'contains',
      attribute: '$id',
      values: ['haiku'],
    })

    // A row opens the model's details.
    await haiku.getByText('200K').click()
    const drawer = page.getByRole('dialog', { name: 'Model' })
    await expect(drawer).toContainText('anthropic/claude-haiku-5-5')
    await expect(drawer).toContainText('200,000 tokens')
    await expect(
      drawer.getByRole('heading', { name: 'Supported parameters' }),
    ).toBeVisible()
    const parameters = drawer
      .getByRole('heading', { name: 'Supported parameters' })
      .locator('../..')
    await expect(
      parameters.getByText('messages', { exact: true }),
    ).toBeVisible()
    await expect(
      parameters.getByText('maxOutputTokens', { exact: true }),
    ).toBeVisible()
    await expect(drawer).toContainText("model: 'anthropic/claude-haiku-5-5'")
    await page.keyboard.press('Escape')
    await expect(drawer).toHaveCount(0)

    // The row's action opens the AI page's drawer with the model filled in.
    await haiku.getByRole('link', { name: 'Create generation' }).click()
    const create = page.getByRole('dialog', { name: 'Create generation' })
    await expect(create).toBeVisible({ timeout: 30_000 })
    await expect(create.getByLabel('Model')).toHaveValue(
      'anthropic/claude-haiku-5-5',
    )
    await expect(page).toHaveURL(
      (url) => url.pathname === `${PROJECT_PATH}/ai` && url.search === '',
    )
    expect(unansweredProductCalls(state)).toEqual([])
  })

  test('a disabled provider lists nothing until it is enabled', async ({
    page,
  }) => {
    const state = await open(page, `${GATEWAY}/providers/openrouter`)

    await expect(page.getByText('This provider is disabled')).toBeVisible({
      timeout: 30_000,
    })
    await expect(page.getByPlaceholder('Search models...')).toHaveCount(0)
    const models = () =>
      sent(state, 'GET', /^\/gateway\/providers\/openrouter\/models/)
    expect(models()).toHaveLength(0)

    await page.getByRole('button', { name: 'Enable provider' }).click()

    await expect(row(page, 'openrouter/gpt-6.1-terra')).toBeVisible()
    await expect(page.getByText('This provider is disabled')).toHaveCount(0)
    const updates = sent(state, 'PATCH', /^\/gateway\/providers\//)
    expect(updates).toHaveLength(1)
    expect(updates[0].path).toBe('/gateway/providers/openrouter/openrouter')
    expect(updates[0].body).toEqual({ enabled: true })
    expect(models().length).toBeGreaterThan(0)
  })

  test('each setting saves on its own, and delete returns to the list', async ({
    page,
  }) => {
    const state = await open(page, `${GATEWAY}/providers/openai/settings`)
    const updates = () =>
      sent(state, 'PATCH', '/gateway/providers/openai/openai')
    const update = (title: string) =>
      card(page, title).getByRole('button', { name: 'Update', exact: true })
    /** Presses the card's Update, and waits for exactly one more request. */
    const save = async (title: string, body: Record<string, unknown>) => {
      const before = updates().length
      await update(title).click()
      await expect.poll(() => updates().length).toBe(before + 1)
      expect(updates()[before].body).toEqual(body)
      await expect(update(title)).toBeDisabled()
    }

    // Name
    const name = card(page, 'Name').getByRole('textbox')
    await expect(name).toHaveValue('OpenAI production', { timeout: 30_000 })
    await expect(update('Name')).toBeDisabled()
    await name.fill('OpenAI EU')
    await save('Name', { name: 'OpenAI EU' })
    await expect(page.getByRole('main')).toContainText('OpenAI EU')

    // API key: the hint follows the new key.
    await expect(card(page, 'API key')).toContainText('sk-pro…9f2c')
    await page.getByLabel('Replace key').fill('sk-proj-rotated-key-7d1e')
    await save('API key', { apiKey: 'sk-proj-rotated-key-7d1e' })
    await expect(card(page, 'API key')).toContainText('sk-pro…7d1e')
    await expect(page.getByLabel('Replace key')).toHaveValue('')

    // Allowed models
    const models = card(page, 'Allowed models')
    await expect(
      models.getByRole('button', { name: 'Remove gpt-6.1-sol' }),
    ).toBeVisible()
    await models.getByRole('textbox').fill('gpt-6-luna')
    await models.getByRole('textbox').press('Enter')
    await save('Allowed models', {
      models: ['gpt-6.1-terra', 'gpt-6.1-sol', 'gpt-6-luna'],
    })

    // Data terms
    const keepsData = page.getByRole('switch', {
      name: 'Provider may keep request data',
    })
    await expect(keepsData).toBeChecked()
    await keepsData.click()
    await save('Data terms', { retention: false })

    // Status
    const enabled = card(page, 'Status').getByRole('switch')
    await expect(enabled).toBeChecked()
    await enabled.click()
    await expect(card(page, 'Status')).toContainText('Disabled')
    await save('Status', { enabled: false })
    expect(updates()).toHaveLength(5)

    // Delete
    await card(page, 'Delete provider')
      .getByRole('button', { name: 'Delete' })
      .click()
    const confirm = page.getByRole('dialog', { name: 'Delete provider' })
    await expect(confirm).toContainText('OpenAI EU')
    expect(sent(state, 'DELETE', /^\/gateway\/providers\//)).toHaveLength(0)
    await confirm.getByRole('button', { name: 'Delete' }).click()

    await expect(page).toHaveURL(new RegExp(`${GATEWAY}$`))
    await expect(row(page, 'anthropic')).toBeVisible()
    await expect(row(page, 'openai')).toHaveCount(0)
    expect(
      sent(state, 'DELETE', /^\/gateway\/providers\//).map((r) => r.path),
    ).toEqual(['/gateway/providers/openai'])
    expect(unansweredProductCalls(state)).toEqual([])
  })
})

test.describe('gateway data policy', () => {
  test('saves regions and retention, each with only what changed', async ({
    page,
  }) => {
    const state = await open(page, `${GATEWAY}/data-policy`)
    const updates = () => sent(state, 'PATCH', POLICY)
    const update = (title: string) =>
      card(page, title).getByRole('button', { name: 'Update', exact: true })
    const save = async (title: string, body: Record<string, unknown>) => {
      const before = updates().length
      await update(title).click()
      await expect.poll(() => updates().length).toBe(before + 1)
      expect(updates()[before].body).toEqual(body)
      await expect(update(title)).toBeDisabled()
    }
    const main = page.getByRole('main')
    const region = (name: string) =>
      main.getByRole('checkbox', { name: new RegExp(`^${name}`) })

    // A project that set no policy allows everything.
    const retention = page.getByRole('switch', {
      name: 'Allow models that keep request data',
    })
    await expect(retention).toBeChecked({ timeout: 30_000 })
    await expect(
      page.getByRole('switch', {
        name: 'Allow models that may train on request data',
      }),
    ).toBeChecked()
    await expect(main.getByRole('checkbox')).toHaveCount(8)
    await expect(main.getByRole('checkbox', { checked: true })).toHaveCount(8)
    await expect(
      page.getByText('Models may run in any region', { exact: false }),
    ).toBeVisible()
    await expect(update('Regions')).toBeDisabled()

    // Without one region, the seven others are named.
    await region('Japan').click()
    await expect(region('Japan')).not.toBeChecked()
    await save('Regions', {
      regions: ['eu', 'us', 'uk', 'ca', 'au', 'sg', 'in'],
    })
    await expect(
      page.getByText(
        'Only models that run in the checked regions are allowed.',
        {
          exact: false,
        },
      ),
    ).toBeVisible()

    // Every region again is the API's "any region".
    await region('Japan').click()
    await save('Regions', { regions: [] })

    await retention.click()
    await save('Data retention', { retention: false })
    await expect(retention).not.toBeChecked()
    expect(updates()).toHaveLength(3)

    // The last region stays: a policy can't allow no region at all.
    for (const name of [
      'European Union',
      'United States',
      'United Kingdom',
      'Canada',
      'Australia',
      'Japan',
      'Singapore',
    ]) {
      await region(name).click()
      await expect(region(name)).not.toBeChecked()
    }
    await expect(region('India')).toBeChecked()
    await expect(region('India')).toBeDisabled()
    expect(updates()).toHaveLength(3)
    expect(unansweredProductCalls(state)).toEqual([])
  })
})

test.describe('gateway coming soon', () => {
  test('guardrails and the router only collect interest', async ({ page }) => {
    const state = await open(page, `${GATEWAY}/guardrails`)
    /** The `featureNotifications` pref the Console sent last. */
    const interest = () =>
      sent(state, 'PATCH', '/account/prefs')
        .map(
          (request) =>
            (request.body?.prefs as Record<string, unknown> | undefined)
              ?.featureNotifications,
        )
        .filter((value) => value !== undefined)
        .at(-1)

    const main = page.getByRole('main')
    const notify = main.getByRole('button', { name: 'Notify me' })
    const notified = main.getByRole('button', { name: 'You will be notified' })

    // Guardrails
    await expect(
      main.getByRole('heading', { name: /^Guardrails/, level: 3 }),
    ).toContainText('Coming soon', { timeout: 30_000 })
    await expect(main.getByText('Guardrails are coming soon')).toBeVisible()
    await expect(main.getByRole('table')).toHaveCount(0)
    await expect(main.getByRole('textbox')).toHaveCount(0)
    expect(interest()).toBeUndefined()

    await notify.click()
    await expect(notified).toBeVisible()
    await expect(notified).toHaveAttribute('aria-pressed', 'true')
    await expect.poll(interest).toBe('gateway-guardrails')

    // A second press takes the interest back.
    await notified.click()
    await expect(notify).toBeVisible()
    await expect.poll(interest).toBe('')

    // Router
    await main.getByRole('tab', { name: 'Router' }).click()
    await expect(
      main.getByRole('heading', { name: /^Router/, level: 3 }),
    ).toContainText('Coming soon')
    await expect(main.getByText('The router is coming soon')).toBeVisible()
    await expect(main.getByRole('table')).toHaveCount(0)
    await expect(main.getByRole('textbox')).toHaveCount(0)

    await notify.click()
    await expect(notified).toBeVisible()
    await expect.poll(interest).toBe('gateway-router')
    expect(
      state.requests.filter((request) => request.path.startsWith('/gateway/')),
    ).toEqual([])
  })
})

test.describe('gateway availability', () => {
  test('a plan without AI shows the upgrade curtain and asks for nothing', async ({
    page,
  }) => {
    const state = createAIGatewayState()
    state.plan = { ...PLAN, supportsAI: false }
    await open(page, GATEWAY, state)
    const curtain = page.getByText('AI is not part of your plan')
    const asked = () =>
      state.requests
        .filter(
          (request) =>
            request.path.startsWith('/gateway/') || request.path === POLICY,
        )
        .map((request) => `${request.method} ${request.path}`)

    await expect(curtain).toBeVisible({ timeout: 30_000 })
    await expect(
      page.getByRole('main').getByRole('link', { name: 'Add provider' }),
    ).toHaveCount(0)
    expect(asked()).toEqual([])

    await page
      .getByRole('main')
      .getByRole('tab', { name: 'Data policy' })
      .click()
    await expect(page).toHaveURL(new RegExp(`${GATEWAY}/data-policy$`))
    await expect(curtain).toBeVisible()
    await expect(
      page.getByRole('switch', { name: 'Allow models that keep request data' }),
    ).toBeDisabled()
    expect(asked()).toEqual([])

    // A provider's own address is gated the same way.
    await page.goto(`${GATEWAY}/providers/openai`, {
      waitUntil: 'domcontentloaded',
    })
    await expect(curtain).toBeVisible({ timeout: 30_000 })
    expect(asked()).toEqual([])
  })

  test('with the gateway flag off the route redirects and the sidebar has no Gateway', async ({
    page,
  }) => {
    const state = await open(page, GATEWAY, createAIGatewayState(), {
      ai: true,
      gateway: false,
    })

    const nav = page.getByRole('navigation', { name: 'Main navigation' })
    await expect(
      nav.getByRole('link', { name: 'AI', exact: true }),
    ).toBeVisible({ timeout: 30_000 })
    await expect(page).toHaveURL((url) => !url.pathname.includes('/gateway'))
    await expect(nav.getByRole('link', { name: 'Gateway' })).toHaveCount(0)
    expect(
      state.requests.filter((request) => request.path.startsWith('/gateway/')),
    ).toEqual([])
  })
})

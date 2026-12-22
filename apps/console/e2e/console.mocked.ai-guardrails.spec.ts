import type { Page } from '@playwright/test'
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
 * AI guardrails: their own tab, and the API keys, functions and sites they are
 * added to.
 *
 * The API is mocked at the network layer (`helpers/ai-api.ts`). Every
 * test seeds its own state and reads back what the Console sent.
 */

const BASE = `/projects/${PROJECT.$id}`
const GUARDRAILS = `${BASE}/ai/guardrails`
const FUNCTION_SETTINGS = `${BASE}/functions/support-bot/settings/executions`
const SITE_SETTINGS = `${BASE}/sites/help-center/settings/build`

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

const row = (page: Page, name: string) =>
  page.getByRole('row').filter({ hasText: name })

const drawer = (page: Page) => page.getByRole('dialog')

/** A card of a settings page, by its title: the title sits in the card's header. */
const card = (page: Page, title: string) =>
  page
    .getByRole('heading', { name: title, exact: true, level: 3 })
    .locator('../..')

/** The guardrails a picker holds, in order. */
const picked = (page: Page) =>
  page.getByRole('listitem').filter({
    has: page.getByRole('button', { name: /^Drag to reorder/ }),
  })

async function pickGuardrail(page: Page, name: string) {
  await page.getByRole('combobox', { name: 'Add guardrail' }).click()
  await page.getByRole('option', { name: new RegExp(name) }).click()
}

test.describe('ai guardrails', () => {
  test('lists what each guardrail looks for, checks and does', async ({
    page,
  }) => {
    const state = await open(page, GUARDRAILS)

    const secrets = row(page, 'No secrets')
    await expect(secrets).toContainText('no-secrets', { timeout: 30_000 })
    await expect(secrets).toContainText('Keys, tokens and passwords')
    await expect(secrets).toContainText('Block')

    const personal = row(page, 'Customer data')
    await expect(personal).toContainText('Personal data')
    await expect(personal).toContainText('Email address, Phone number+1')
    await expect(personal).toContainText('Redact')

    const regex = row(page, 'Order numbers')
    await expect(regex).toContainText('ORD-[0-9]{8}')
    await expect(regex).toContainText('Input and output')

    const words = row(page, 'Competitor names')
    await expect(words).toContainText('Globex, Initech+1')
    await expect(words).toContainText('Output')
    await expect(words).toContainText('Flag')

    const list = sent(state, 'GET', '/ai/guardrails')
    expect(list.length).toBeGreaterThan(0)
    expect(queriesOf(list[0].url)).toEqual([{ method: 'limit', values: [100] }])
    expect(unansweredProductCalls(state)).toEqual([])
  })

  test('the first one is created from the empty state, by type', async ({
    page,
  }) => {
    const state = createAIState({ guardrails: [] })
    await open(page, GUARDRAILS, state)
    await expect(page.getByText('No guardrails yet')).toBeVisible({
      timeout: 30_000,
    })
    await page
      .getByRole('main')
      .getByRole('button', { name: 'Create guardrail' })
      .last()
      .click()

    const create = drawer(page).getByRole('button', {
      name: 'Create',
      exact: true,
    })
    await expect(
      drawer(page).getByRole('tab', { name: 'Secrets' }),
    ).toHaveAttribute('aria-selected', 'true')
    await drawer(page).getByLabel('Name').fill('Emails')
    // The API has no default action.
    await expect(create).toBeDisabled()
    await drawer(page).getByRole('radio', { name: 'Redact' }).click()
    await expect(create).toBeEnabled()

    // Personal data needs at least one type. Redacting it keeps the values.
    await drawer(page).getByRole('tab', { name: 'Personal data' }).click()
    await expect(create).toBeDisabled()
    await expect(
      drawer(page).getByText('Input values are put back in the answer.'),
    ).toBeVisible()
    await drawer(page).getByText('Email address', { exact: true }).click()
    await drawer(page).getByText('IBAN', { exact: true }).click()

    // Reserved IDs are refused before the API is asked.
    await drawer(page).getByText('Auto-generated').click()
    await drawer(page).getByLabel('Guardrail ID').fill('words')
    await expect(
      drawer(page).getByText('This ID is reserved by Appwrite.'),
    ).toBeVisible()
    await expect(create).toBeDisabled()
    await drawer(page).getByLabel('Guardrail ID').fill('emails')

    // A redacted answer can't be streamed.
    const streams = drawer(page).getByText('Streamed requests will fail')
    await expect(streams).toHaveCount(0)
    await drawer(page).getByRole('checkbox', { name: 'Output' }).click()
    await expect(streams).toBeVisible()

    await create.click()
    await expect(drawer(page)).toHaveCount(0)
    await expect(row(page, 'Emails')).toContainText('Email address, IBAN')
    const creates = sent(state, 'POST', /^\/ai\/guardrails\//)
    expect(creates.map(({ path, body }) => ({ path, body }))).toEqual([
      {
        path: '/ai/guardrails/personal-data',
        body: {
          guardrailId: 'emails',
          name: 'Emails',
          personalDataTypes: ['email', 'iban'],
          action: 'redact',
          targets: ['input', 'output'],
        },
      },
    ])
  })

  test('a pattern the API refuses keeps the form and says why', async ({
    page,
  }) => {
    const state = await open(page, GUARDRAILS)
    await page
      .getByRole('button', { name: 'Create guardrail' })
      .click({ timeout: 30_000 })
    await drawer(page).getByRole('tab', { name: 'Regex' }).click()
    await drawer(page).getByLabel('Name').fill('Ticket numbers')
    const patterns = drawer(page).getByLabel('Patterns')
    await patterns.fill('(')
    await patterns.press('Enter')
    await drawer(page).getByRole('radio', { name: 'Flag' }).click()
    await drawer(page)
      .getByRole('button', { name: 'Create', exact: true })
      .click()
    await expect(
      drawer(page).getByText('missing closing parenthesis at offset 1'),
    ).toBeVisible()

    await drawer(page).getByRole('button', { name: 'Remove (' }).click()
    await patterns.fill('TICKET-[0-9]+, please')
    await patterns.press('Enter')
    await drawer(page)
      .getByRole('button', { name: 'Create', exact: true })
      .click()
    await expect(row(page, 'Ticket numbers')).toBeVisible()
    const [, created] = sent(state, 'POST', '/ai/guardrails/regex')
    expect(created.body).toMatchObject({
      regexPatterns: ['TICKET-[0-9]+, please'],
      targets: ['input'],
    })
  })

  test('an update sends only what changed, to the method of its type', async ({
    page,
  }) => {
    const state = await open(page, GUARDRAILS)
    await row(page, 'Competitor names')
      .getByText('Globex')
      .click({ timeout: 30_000 })
    await expect(page).toHaveURL(/guardrailId=competitors/)
    const update = drawer(page).getByRole('button', { name: 'Update' })
    await expect(update).toBeDisabled()
    // The type can't change.
    await expect(drawer(page).getByRole('tab')).toHaveCount(0)

    const words = drawer(page).getByRole('textbox', { name: 'Words' })
    await words.fill('Hooli')
    await words.press('Enter')
    await drawer(page).getByRole('radio', { name: 'Block' }).click()
    await update.click()

    await expect(drawer(page)).toHaveCount(0)
    await expect(page).toHaveURL((url) => !url.search.includes('guardrailId'))
    await expect(row(page, 'Competitor names')).toContainText('Block')
    const [change] = sent(state, 'PATCH', /^\/ai\/guardrails\//)
    expect(change.path).toBe('/ai/guardrails/words/competitors')
    expect(change.body).toEqual({
      wordsList: ['Globex', 'Initech', 'Umbrella Cloud', 'Hooli'],
      action: 'block',
    })
  })

  test('deleting one warns, and takes it off what uses it', async ({
    page,
  }) => {
    const state = await open(page, FUNCTION_SETTINGS)
    await expect(picked(page)).toHaveText([/No secrets/], { timeout: 30_000 })

    await page
      .getByRole('navigation', { name: 'Main navigation' })
      .getByRole('link', { name: AI_NAV_NAME })
      .click()
    await page.getByRole('tab', { name: 'Guardrails' }).click()
    await page.getByRole('button', { name: 'Actions for No secrets' }).click()
    await page.getByRole('menuitem', { name: 'Delete' }).click()
    await expect(
      drawer(page).getByText(
        'It is taken off every API key, function and site that uses it',
      ),
    ).toBeVisible()
    await drawer(page).getByRole('button', { name: 'Delete' }).click()
    await expect(row(page, 'No secrets')).toHaveCount(0)
    expect(sent(state, 'DELETE', '/ai/guardrails/no-secrets')).toHaveLength(1)

    // The function's settings, opened again without a reload, read it again.
    await page.goBack()
    await expect(page).toHaveURL(new RegExp(`${FUNCTION_SETTINGS}$`))
    await expect(card(page, 'Guardrails')).toBeVisible()
    await expect(
      page.getByRole('combobox', { name: 'Add guardrail' }),
    ).toBeVisible()
    await expect(picked(page)).toHaveCount(0)
  })

  test('without the write scope guardrails can only be read', async ({
    page,
  }) => {
    const state = createAIState()
    state.scopes = state.scopes.filter((s) => s !== 'ai.guardrails.write')
    await open(page, GUARDRAILS, state)
    await expect(row(page, 'Order numbers')).toBeVisible({ timeout: 30_000 })
    await expect(
      page.getByRole('button', { name: 'Create guardrail' }),
    ).toBeDisabled()
    await page
      .getByRole('button', { name: 'Actions for Order numbers' })
      .click()
    for (const name of ['Update', 'Delete']) {
      await expect(page.getByRole('menuitem', { name })).toBeDisabled()
    }
    await page.keyboard.press('Escape')

    await row(page, 'Order numbers').getByText('ORD-[0-9]{8}').click()
    await expect(drawer(page).getByLabel('Name')).toBeDisabled()
    await expect(
      drawer(page).getByRole('radio', { name: 'Redact' }),
    ).toBeDisabled()
    await expect(
      drawer(page).getByRole('button', { name: 'Update' }),
    ).toBeDisabled()
  })

  test('a plan without AI shows the upgrade curtain and asks for nothing', async ({
    page,
  }) => {
    const state = createAIState({ plan: { ...PLAN, supportsAI: false } })
    await open(page, GUARDRAILS, state)
    await expect(page.getByText('AI is not part of your plan')).toBeVisible({
      timeout: 30_000,
    })
    await expect(
      page.getByRole('button', { name: 'Create guardrail' }),
    ).toHaveCount(0)
    expect(sent(state, 'GET', /^\/ai\//)).toEqual([])
  })
})

test.describe('ai guardrails of API keys, functions and sites', () => {
  test('a function saves its guardrails in the order they run', async ({
    page,
  }) => {
    const state = await open(page, FUNCTION_SETTINGS)
    const save = card(page, 'Guardrails').getByRole('button', {
      name: 'Update',
    })
    await expect(picked(page)).toHaveText([/No secrets/], { timeout: 30_000 })
    await expect(save).toBeDisabled()

    await pickGuardrail(page, 'Customer data')
    await expect(picked(page)).toHaveText([/No secrets/, /Customer data/])
    await expect(picked(page).last()).toContainText('Personal data')
    await expect(picked(page).last()).toContainText('Redact')

    // Reordered with the keyboard: up one place.
    const handle = page.getByRole('button', {
      name: 'Drag to reorder Customer data',
    })
    await handle.focus()
    await page.keyboard.press('Space')
    await expect(handle).toHaveAttribute('aria-pressed', 'true')
    await page.keyboard.press('ArrowUp')
    // Dropped once the move is announced: it takes a frame to land.
    await expect(
      page.getByText('was moved over droppable area no-secrets'),
    ).toBeAttached()
    await page.keyboard.press('Space')
    await expect(picked(page)).toHaveText([/Customer data/, /No secrets/])

    await save.click()
    await expect(page.getByText('Function updated successfully')).toBeVisible()
    await expect(save).toBeDisabled()
    const [update] = sent(state, 'PUT', '/functions/support-bot')
    expect(update.body).toMatchObject({
      name: 'Support bot',
      scopes: ['ai.generations.write'],
      timeout: 15,
      guardrailIds: ['customer-data', 'no-secrets'],
    })

    // Saving another card leaves the guardrails out, so the API keeps them.
    await card(page, 'Scopes')
      .getByRole('button', { name: 'Deselect all' })
      .click()
    await card(page, 'Scopes').getByRole('button', { name: 'Update' }).click()
    await expect
      .poll(() => sent(state, 'PUT', '/functions/support-bot').length)
      .toBe(2)
    const [, scopes] = sent(state, 'PUT', '/functions/support-bot')
    expect(scopes.body).toMatchObject({ scopes: [] })
    expect(scopes.body).not.toHaveProperty('guardrailIds')
    await expect(picked(page)).toHaveText([/Customer data/, /No secrets/])
  })

  test('a site adds guardrails, and removes them all', async ({ page }) => {
    const state = await open(page, SITE_SETTINGS)
    const save = card(page, 'Guardrails').getByRole('button', {
      name: 'Update',
    })
    await expect(
      page.getByRole('combobox', { name: 'Add guardrail' }),
    ).toBeVisible({ timeout: 30_000 })
    await pickGuardrail(page, 'Order numbers')
    await save.click()
    await expect(page.getByText('Guardrails updated')).toBeVisible()
    await page.getByRole('button', { name: 'Remove Order numbers' }).click()
    await save.click()
    await expect
      .poll(() =>
        sent(state, 'PUT', '/sites/help-center').map(
          (request) => request.body?.guardrailIds,
        ),
      )
      .toEqual([['order-numbers'], []])
    expect(sent(state, 'PUT', '/sites/help-center')[0].body).toMatchObject({
      framework: 'nextjs',
      buildCommand: 'npm run build',
      scopes: ['ai.generations.write'],
    })
  })

  test('a project without guardrails links to where they are created', async ({
    page,
  }) => {
    const state = createAIState({ guardrails: [] })
    await open(page, SITE_SETTINGS, state)
    await expect(
      page.getByText('This project has no guardrails yet.'),
    ).toBeVisible({ timeout: 30_000 })
    await card(page, 'Guardrails')
      .getByRole('link', { name: 'Create guardrail' })
      .click()
    await expect(page).toHaveURL(new RegExp(`${GUARDRAILS}$`))
    await expect(page.getByText('No guardrails yet')).toBeVisible()
  })

  test('an API key is created with guardrails, and updated without touching them', async ({
    page,
  }) => {
    const state = await open(page, `${BASE}/api-keys`)
    await page
      .getByRole('button', { name: 'Create API key' })
      .first()
      .click({ timeout: 30_000 })
    await drawer(page).getByLabel('Name').fill('Chat')
    await pickGuardrail(page, 'Competitor names')
    await pickGuardrail(page, 'No secrets')
    await drawer(page).getByRole('button', { name: 'Create API key' }).click()
    await expect(drawer(page).getByText('Your new API key')).toBeVisible()
    await drawer(page).getByRole('button', { name: 'Done' }).click()
    expect(sent(state, 'POST', '/project/keys')[0].body).toMatchObject({
      name: 'Chat',
      guardrailIds: ['competitors', 'no-secrets'],
    })

    // Only the name changes: the guardrails are left out.
    const edit = async () => {
      await page
        .getByRole('button', { name: 'Actions', exact: true })
        .first()
        .click()
      await page.getByRole('menuitem', { name: 'Update' }).click()
      await expect(picked(page)).toHaveText([/No secrets/, /Customer data/])
    }
    const save = drawer(page).getByRole('button', { name: 'Update API key' })
    await edit()
    await drawer(page).getByLabel('Name').fill('Backend server')
    await save.click()
    await expect(drawer(page)).toHaveCount(0)
    const updates = () => sent(state, 'PUT', '/project/keys/key-backend')
    expect(updates()[0].body).toMatchObject({ name: 'Backend server' })
    expect(updates()[0].body).not.toHaveProperty('guardrailIds')

    await edit()
    await page.getByRole('button', { name: 'Remove No secrets' }).click()
    await save.click()
    await expect(drawer(page)).toHaveCount(0)
    expect(updates()[1].body).toMatchObject({ guardrailIds: ['customer-data'] })
  })

  for (const [name, change] of [
    ['the AI flag is off', { features: { ai: false } }],
    ['the plan has no AI', { plan: { ...PLAN, supportsAI: false } }],
    ['the member may not read guardrails', { scope: 'ai.guardrails.read' }],
  ] as const) {
    test(`nothing shows when ${name}`, async ({ page }) => {
      const state = createAIState()
      if ('plan' in change) state.plan = change.plan
      if ('scope' in change) {
        state.scopes = state.scopes.filter((item) => item !== change.scope)
      }
      await open(
        page,
        FUNCTION_SETTINGS,
        state,
        'features' in change ? change.features : undefined,
      )
      await expect(card(page, 'Scopes')).toBeVisible({ timeout: 30_000 })
      await expect(card(page, 'Guardrails')).toHaveCount(0)

      await page.goto(SITE_SETTINGS, { waitUntil: 'domcontentloaded' })
      await expect(card(page, 'Scopes')).toBeVisible({ timeout: 30_000 })
      await expect(card(page, 'Guardrails')).toHaveCount(0)

      await page.goto(`${BASE}/api-keys`, { waitUntil: 'domcontentloaded' })
      await page
        .getByRole('button', { name: 'Create API key' })
        .first()
        .click({ timeout: 30_000 })
      await expect(drawer(page).getByLabel('Name')).toBeVisible()
      await expect(
        drawer(page).getByText('Guardrails', { exact: true }),
      ).toHaveCount(0)
      expect(sent(state, 'GET', /^\/ai\/guardrails/)).toEqual([])
    })
  }
})

test.describe('ai guardrails of generations', () => {
  test('a generation links to the guardrails that found something', async ({
    page,
  }) => {
    const state = await open(page, `${BASE}/ai?generationId=gen-text-async`)
    const found = drawer(page).getByRole('link', { name: 'Customer data' })
    await expect(found).toBeVisible({ timeout: 30_000 })
    // Deleted since: there is nothing to link to.
    await expect(drawer(page).getByText('old-words')).toBeVisible()
    await expect(
      drawer(page).getByRole('link', { name: 'old-words' }),
    ).toHaveCount(0)

    await found.click()
    await expect(page).toHaveURL(/\/ai\/guardrails\?guardrailId=customer-data/)
    await expect(drawer(page).getByLabel('Name')).toHaveValue('Customer data')

    await page.goto(`${BASE}/ai/generations`, {
      waitUntil: 'domcontentloaded',
    })
    await page
      .getByRole('button', { name: 'Filters' })
      .click({ timeout: 30_000 })
    const filters = page.getByRole('tabpanel', { name: 'Filters' })
    await filters.getByRole('combobox').first().click()
    await page.getByRole('option', { name: 'Guardrail ID' }).click()
    await filters.getByRole('textbox').fill('customer-data')
    await filters.getByRole('button', { name: 'Add filter' }).click()
    // The open popover hides the page from roles.
    await expect(page.locator('tbody tr')).toHaveCount(1)
    await expect(page.locator('tbody tr')).toContainText('gen-text-async')
    const list = sent(state, 'GET', '/ai/generations').at(-1)
    expect(queriesOf(list!.url)).toContainEqual({
      method: 'contains',
      attribute: 'guardrailIds',
      values: ['customer-data'],
    })
  })
})

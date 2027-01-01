import type { Page } from '@playwright/test'
import { expect, test } from './fixtures'
import {
  createAIState,
  mockAIApi,
  PROJECT,
  requestsSent as sent,
  unansweredProductCalls,
  type AIState,
} from './helpers/ai-api'

/**
 * The AI product's Overview tab: usage, the newest generations, and a card for
 * each tab with a link to it. The generations list moved to its own tab, and
 * the links that opened it on the AI page still do.
 *
 * The API is mocked at the network layer (`helpers/ai-api.ts`).
 */

const AI = `/projects/${PROJECT.$id}/ai`
const GENERATIONS = `${AI}/generations`

async function open(
  page: Page,
  path: string,
  state: AIState = createAIState(),
) {
  await mockAIApi(page, String(test.info().project.use.baseURL), state)
  await page.goto(path, { waitUntil: 'domcontentloaded' })
  return state
}

const main = (page: Page) => page.getByRole('main')

/** An overview card, by its title. */
const card = (page: Page, title: string) =>
  main(page)
    .locator('div.rounded-xl')
    .filter({ has: page.getByRole('heading', { name: title, exact: true }) })

test.describe('ai overview', () => {
  test('opens first, with usage, the newest generations and every tab', async ({
    page,
  }) => {
    const state = await open(page, AI)

    const tabs = main(page).getByRole('tablist').first()
    await expect(tabs.getByRole('tab', { name: 'Overview' })).toHaveAttribute(
      'aria-selected',
      'true',
      { timeout: 30_000 },
    )

    // Usage comes first: what it cost, input with the share read from the
    // prompt cache, and output, with the way to the full usage page.
    const usage = card(page, 'Usage')
    await expect(usage.getByText('Spend')).toBeVisible()
    await expect(usage.getByText('$1.28')).toBeVisible()
    await expect(usage.getByText('Last 24 hours')).toBeVisible()
    await expect(usage.getByText('Input tokens')).toBeVisible()
    await expect(usage.getByText('40% cached')).toBeVisible()
    await expect(usage.getByText('Output tokens')).toBeVisible()
    await expect(
      usage.getByRole('link', { name: 'View usage' }),
    ).toHaveAttribute('href', `/projects/${PROJECT.$id}/usage/ai`)

    // The newest five generations, each opening its details.
    const recent = card(page, 'Recent generations')
    await expect(recent.locator('tbody tr')).toHaveCount(5)
    await expect(
      recent.getByText(`${state.generations.length} generations`),
    ).toBeVisible()
    await expect(recent.locator('tbody tr').nth(1)).toContainText('$0.000412')
    const listed = sent(state, 'GET', '/ai/generations')
    expect(listed.length).toBeGreaterThan(0)

    // The costliest first, and a project's own provider, without a cost, last.
    const models = card(page, 'Top models').getByRole('link', { name: '/' })
    await expect(models).toHaveText([
      /appwrite\/gpt-image-2.*\$1\.02.*12 requests/,
      /appwrite\/gpt-5\.2.*\$0\.264.*21 requests/,
      /openai\/gpt-6\.1-terra.*-.*24 requests/,
    ])

    await expect(card(page, 'Providers')).toContainText('OpenAI production')
    await expect(card(page, 'Providers')).toContainText('4 of 5 enabled')
    await expect(card(page, 'Guardrails')).toContainText('No secrets')
    await expect(card(page, 'Data policy')).toContainText('Any region')
    await expect(card(page, 'Router')).toContainText('Coming soon')
    await expect(card(page, 'Connect')).toContainText(PROJECT.$id)

    for (const [title, name, href] of [
      ['Providers', 'View providers', `${AI}/providers`],
      ['Guardrails', 'View guardrails', `${AI}/guardrails`],
      ['Data policy', 'View data policy', `${AI}/data-policy`],
      ['Router', 'View router', `${AI}/router`],
      ['Recent generations', 'View all', GENERATIONS],
    ]) {
      await expect(
        card(page, title).getByRole('link', { name, exact: true }),
      ).toHaveAttribute('href', href)
    }

    // A guardrail opens its drawer on the Guardrails tab.
    await card(page, 'Guardrails')
      .getByRole('link', { name: /No secrets/ })
      .click()
    await expect(page).toHaveURL(
      (url) =>
        url.pathname === `${AI}/guardrails` &&
        url.searchParams.get('guardrailId') === 'no-secrets',
    )
    await page.goBack()

    // A generation opens its details on the Generations tab.
    const first = recent.locator('tbody tr').first()
    await expect(first).toBeVisible({ timeout: 30_000 })
    await first.getByRole('cell').nth(1).click()
    await expect(page).toHaveURL(
      (url) =>
        url.pathname === GENERATIONS && url.searchParams.has('generationId'),
    )
    await expect(
      page.getByRole('dialog').filter({ hasText: 'Generation details' }),
    ).toBeVisible()

    expect(unansweredProductCalls(state)).toEqual([])
  })

  test('Connect opens the dialog on its AI tab', async ({ page }) => {
    await open(page, AI)
    await card(page, 'Connect')
      .getByRole('button', { name: 'Connect', exact: true })
      .click({ timeout: 30_000 })
    const dialog = page.getByRole('dialog', { name: 'Connect to your project' })
    await expect(
      dialog.getByRole('tab', { name: 'AI', exact: true }),
    ).toHaveAttribute('aria-selected', 'true')
  })

  test('a project with nothing yet says so on each card', async ({ page }) => {
    const state = createAIState({ generations: [], guardrails: [] })
    await open(page, AI, state)

    const recent = card(page, 'Recent generations')
    await expect(recent.getByText('No generations yet').first()).toBeVisible({
      timeout: 30_000,
    })
    await expect(
      recent.getByRole('link', { name: 'Create generation' }),
    ).toHaveAttribute('href', `${GENERATIONS}?create=text`)
    await expect(
      card(page, 'Guardrails').getByText('No guardrails yet').first(),
    ).toBeVisible()
    // Appwrite's own provider is always there.
    await expect(card(page, 'Providers')).toContainText('Appwrite')
  })

  test('the old links to the generations list still open it', async ({
    page,
  }) => {
    await open(page, `${AI}?generationId=gen-text-async`)
    await expect(page).toHaveURL(
      (url) =>
        url.pathname === GENERATIONS &&
        url.searchParams.get('generationId') === 'gen-text-async',
      { timeout: 30_000 },
    )
    await expect(
      page.getByRole('dialog').filter({ hasText: 'Generation details' }),
    ).toBeVisible()
  })
})

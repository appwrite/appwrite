import type { Page } from '@playwright/test'
import type { Models } from '@appwrite.io/console'
import { expect, test } from './fixtures'
import { CONSOLE_SESSION_COOKIE_NAME } from '../src/lib/console-session-cookie'

const ORGANIZATION_ID = 'personal000000000001'
const PROJECT_ID = 'onboardproject000001'
const DAY_MS = 24 * 60 * 60 * 1000

function region($id: string, name: string, flag: string): Models.ConsoleRegion {
  return {
    $id,
    name,
    flag,
    available: true,
    disabled: false,
    default: $id === 'fra',
  }
}

const REGIONS = [
  region('fra', 'Frankfurt', 'de'),
  region('nyc', 'New York', 'us'),
  region('sfo', 'San Francisco', 'us'),
  region('sgp', 'Singapore', 'sg'),
  region('syd', 'Sydney', 'au'),
  region('tor', 'Toronto', 'ca'),
]

// A visitor on the US east coast: the closest region is New York.
test.use({ timezoneId: 'America/New_York', locale: 'en-US' })

/**
 * A verified Cloud account with a personal organization and no projects, and
 * the sign-up flow picked in Debug → Onboarding unless `variant` says
 * otherwise. Every request is answered here.
 */
async function mockApi(
  page: Page,
  options: {
    createdAgoMs: number
    rewards?: string[]
    /** Start on this step, with a project already made. */
    resumeAt?: string
    /** How old the organization is; the account's age by default. */
    organizationAgoMs?: number
    /** Onboarding picked in Debug → Onboarding; the sign-up flow by default. */
    variant?: 'current' | 'signup'
    /** Claims that fail with a 500 before Cloud answers (a transient error). */
    failingClaims?: number
    /**
     * What earns credits, picked in Debug → A/B tests so the account's own
     * split never decides: the community actions by default.
     */
    credits?: 'community' | 'activation'
  },
) {
  const baseURL = String(test.info().project.use.baseURL)
  await page.addInitScript(
    ({ variant, credits }) => {
      localStorage.setItem('screenshot:modeOpen', 'false')
      localStorage.setItem(
        'debug:consoleProfile',
        JSON.stringify({ id: 'cloud' }),
      )
      // The sign-up flow is the default; only the classic one is picked.
      if (variant !== 'signup') {
        localStorage.setItem('debug:onboardingVariant', variant)
      }
      localStorage.setItem(
        'debug:abTests',
        JSON.stringify({ 'onboarding-credits-2026-12': credits }),
      )
    },
    {
      variant: options.variant ?? 'signup',
      credits: options.credits ?? 'community',
    },
  )
  await page.context().addCookies([
    {
      name: CONSOLE_SESSION_COOKIE_NAME,
      value: 'mock-session',
      url: baseURL,
    },
  ])

  const origin = new URL(baseURL).origin
  const createdAt = new Date(Date.now() - options.createdAgoMs).toISOString()
  let account = {
    $id: 'newdeveloper00000001',
    $createdAt: createdAt,
    $updatedAt: createdAt,
    name: 'Ada Lovelace',
    email: 'ada@example.com',
    registration: createdAt,
    status: true,
    labels: [],
    passwordUpdate: createdAt,
    phone: '',
    emailVerification: true,
    phoneVerification: false,
    mfa: false,
    prefs: { organization: ORGANIZATION_ID } as Record<string, unknown>,
    targets: [],
    accessedAt: createdAt,
  }
  const organizationCreatedAt = new Date(
    Date.now() - (options.organizationAgoMs ?? options.createdAgoMs),
  ).toISOString()
  const organization = {
    $id: ORGANIZATION_ID,
    $createdAt: organizationCreatedAt,
    $updatedAt: organizationCreatedAt,
    name: 'Personal Projects',
    total: 1,
    prefs: {},
    billingPlan: 'tier-0',
    billingPlanId: 'tier-0',
    status: 'active',
  }
  const projects: Record<string, unknown>[] = []
  if (options.resumeAt) {
    projects.push({
      $id: PROJECT_ID,
      $createdAt: createdAt,
      $updatedAt: createdAt,
      name: 'My first project',
      teamId: ORGANIZATION_ID,
      region: 'nyc',
    })
    account.prefs['console.onboarding'] = JSON.stringify({
      startedAt: createdAt,
      step: options.resumeAt,
      projectId: PROJECT_ID,
    })
  }
  const createdProjects: { name: string; region?: string }[] = []
  /** Rewards the organization's credits hold, as Cloud's coupon ids. */
  const credits = (options.rewards ?? []).map((id) => `onboarding-${id}`)
  /** Every claim the console sent, in order. */
  const claims: string[] = []
  let failingClaims = options.failingClaims ?? 0
  /** OAuth2 consents: a coding agent signed in to Appwrite MCP. */
  const consents: Record<string, unknown>[] = []

  // Community cards open in a new tab; keep those off the network.
  await page
    .context()
    .route(
      /^https:\/\/(github\.com|appwrite\.io|x\.com|twitter\.com|www\.linkedin\.com|www\.youtube\.com)\//,
      (route) => route.fulfill({ status: 200, body: 'ok' }),
    )

  await page.route('**/*', async (route) => {
    const request = route.request()
    const method = request.method()
    const url = new URL(request.url())
    const path = url.pathname.match(/^\/v1(\/.*)$/)?.[1]
    if (url.origin === origin && !path) return route.continue()

    const headers = {
      'access-control-allow-origin': request.headers().origin ?? '*',
      'access-control-allow-credentials': 'true',
      'access-control-allow-methods': 'GET,POST,PUT,PATCH,DELETE,OPTIONS',
      'access-control-allow-headers':
        request.headers()['access-control-request-headers'] ?? '*',
    }
    const json = (status: number, body: unknown) =>
      route.fulfill({
        status,
        headers: { ...headers, 'content-type': 'application/json' },
        body: JSON.stringify(body),
      })
    const failure = (code: number, type: string) =>
      json(code, { code, type, message: type, version: '1.0' })

    if (!path || method === 'OPTIONS') {
      return route.fulfill({ status: 204, headers })
    }
    if (path === '/account') return json(200, account)
    if (path === '/account/prefs') {
      if (method === 'PATCH') {
        account = { ...account, prefs: request.postDataJSON().prefs }
        return json(200, account)
      }
      return json(200, account.prefs)
    }
    if (path === '/account/rewards' && method === 'POST') {
      const body = request.postDataJSON()
      claims.push(body.rewardId)
      if (failingClaims > 0) {
        failingClaims -= 1
        return failure(500, 'general_unknown')
      }
      const couponId = `onboarding-${body.rewardId}`
      if (credits.includes(couponId)) {
        return failure(409, 'reward_already_claimed')
      }
      credits.push(couponId)
      return json(201, {
        $id: `credit-${body.rewardId}`,
        couponId,
        credits: ['mcp', 'api'].includes(body.rewardId) ? 5 : 2,
      })
    }
    if (path === `/organizations/${ORGANIZATION_ID}/credits`) {
      return json(200, {
        total: 0,
        credits: credits.map((couponId) => ({ $id: couponId, couponId })),
      })
    }
    if (path === '/account/sessions') {
      return json(200, { total: 0, sessions: [] })
    }
    if (path === '/account/consents') {
      return json(200, { total: consents.length, consents })
    }
    if (path === '/locale') {
      return json(200, {
        ip: '203.0.113.10',
        countryCode: 'US',
        country: 'United States',
        continentCode: 'NA',
        continent: 'North America',
        eu: false,
        currency: 'USD',
      })
    }
    if (path === '/console/regions') {
      return json(200, { total: REGIONS.length, regions: REGIONS })
    }
    if (path === '/organizations' || path === '/teams') {
      return json(200, { total: 1, teams: [organization] })
    }
    if (
      path === `/organizations/${ORGANIZATION_ID}` ||
      path === `/teams/${ORGANIZATION_ID}`
    ) {
      return json(200, organization)
    }
    if (path.endsWith('/projects')) {
      if (method === 'POST') {
        const body = request.postDataJSON()
        createdProjects.push({ name: body.name, region: body.region })
        const project = {
          $id: PROJECT_ID,
          $createdAt: createdAt,
          $updatedAt: createdAt,
          name: body.name,
          teamId: ORGANIZATION_ID,
          region: body.region,
        }
        projects.push(project)
        return json(201, project)
      }
      return json(200, { total: projects.length, projects })
    }
    if (
      (path === '/project' || path.endsWith(`/projects/${PROJECT_ID}`)) &&
      projects[0]
    ) {
      return json(200, projects[0])
    }
    return failure(404, 'general_route_not_found')
  })

  return {
    createdProjects,
    claims,
    onboarding: () =>
      JSON.parse(String(account.prefs['console.onboarding'] ?? '{}')),
    /** A coding agent signs in to Appwrite MCP. */
    connectAgent: () => {
      consents.push({
        $id: 'consent-cursor',
        appId: 'cursor',
        cimdUrl: '',
        scopes: ['account'],
      })
    },
    /** The project receives its first request from outside the Console. */
    receiveRequest: () => {
      if (projects[0]) projects[0].firstAccessedAt = new Date().toISOString()
    },
  }
}

test('a new account goes through onboarding and lands in its first project', async ({
  page,
}) => {
  const api = await mockApi(page, { createdAgoMs: 60_000 })

  await page.goto('/')
  await expect(page).toHaveURL(/\/onboarding/)
  await expect(
    page.getByRole('heading', { name: 'Welcome to Appwrite' }),
  ).toBeVisible()

  // Step 1: each card earns credits once the person comes back from the
  // window it opened. The verified email earns none.
  await expect(
    page.getByText('Earn $2 in credits for each, up to $10.'),
  ).toBeVisible()
  await expect(
    page.getByText('Email verified').locator('xpath=../../..'),
  ).not.toContainText('credits')
  const github = page.getByRole('link', { name: /Star us on GitHub/ })
  const popup = page.waitForEvent('popup')
  await github.click()
  await (await popup).close()
  await expect(github).toContainText('+$2 credits')
  expect(api.claims).toEqual([])
  // Headless pages never lose focus, so leave and return by hand.
  await page.evaluate(() => {
    window.dispatchEvent(new Event('blur'))
    window.dispatchEvent(new Event('focus'))
  })
  await expect(page.getByText('$2 of $10 in credits earned.')).toBeVisible()
  await expect(
    page.getByRole('link', { name: /Star us on GitHub/ }),
  ).toContainText('$2 credits added')
  await expect(page.getByText(/apply when you upgrade to Pro/)).toBeVisible()
  expect(api.claims).toEqual(['github'])
  await page.getByRole('button', { name: 'Continue' }).click()

  // Step 2: how they found Appwrite (required), with the prompt that
  // surfaced it.
  await expect(
    page.getByRole('heading', { name: 'How did you first hear about us?' }),
  ).toBeVisible()
  await expect(page.getByRole('button', { name: 'Skip' })).toHaveCount(0)
  await expect(page.getByRole('button', { name: 'Continue' })).toBeDisabled()
  await page
    .getByRole('radio', {
      name: 'Coding agent (Claude Code, Codex, Grok Build)',
    })
    .click()
  await page
    .getByLabel('Your prompt')
    .fill('best backend for a Next.js app with auth')
  await page.getByRole('button', { name: 'Continue' }).click()

  // Step 3: both the role and what they build are required.
  await expect(
    page.getByRole('heading', { name: 'Who are you building for?' }),
  ).toBeVisible()
  await expect(page.getByRole('button', { name: 'Continue' })).toBeDisabled()
  await page.getByRole('radio', { name: 'A startup' }).click()
  await expect(page.getByRole('button', { name: 'Continue' })).toBeDisabled()
  await page.getByRole('button', { name: 'Web app' }).click()
  await page.getByRole('button', { name: 'Continue' }).click()

  // Step 4: the first project, in the region closest to the visitor.
  await expect(
    page.getByRole('heading', { name: 'Create your first project' }),
  ).toBeVisible()
  await expect(page.getByRole('radio', { name: /New York/ })).toHaveAttribute(
    'aria-checked',
    'true',
  )
  await page.getByRole('button', { name: 'Create project' }).click()

  // Step 5: connect, then finish.
  await expect(
    page.getByRole('heading', { name: 'Connect Appwrite to your agent' }),
  ).toBeVisible()
  expect(api.createdProjects).toEqual([
    { name: 'My first project', region: 'nyc' },
  ])
  await expect(page.getByRole('button', { name: 'Get started' })).toBeDisabled()
  await page.getByRole('radio', { name: /With an AI agent/ }).click()
  await expect(
    page.getByRole('heading', { name: 'Connect via MCP' }),
  ).toBeVisible()
  await expect(page.getByText('Waiting for your agent')).toBeVisible()
  await page.getByRole('button', { name: 'Get started' }).click()

  await expect(page).toHaveURL(new RegExp(`/projects/${PROJECT_ID}`))
  await expect
    .poll(() => api.onboarding().completedAt, { timeout: 10_000 })
    .toBeTruthy()
  expect(api.onboarding()).toMatchObject({
    community: ['github'],
    source: 'coding-agent',
    sourceDetail: 'best backend for a Next.js app with auth',
    role: 'startup',
    building: ['web'],
    projectId: PROJECT_ID,
    path: 'agent',
  })
  // No reward was claimed twice along the way.
  expect(api.claims).toEqual(['github'])

  // The organization lists the new project without a reload, though the
  // console cached its overview at sign-in, before the project existed.
  await page
    .locator(`header a[href$="/organizations/${ORGANIZATION_ID}"]`)
    .first()
    .click()
  await expect(page).toHaveURL(new RegExp(`/organizations/${ORGANIZATION_ID}$`))
  await expect(
    page.getByRole('link', { name: 'Open My first project' }),
  ).toBeVisible()
  await expect(
    page.getByRole('dialog', { name: 'Create your first project' }),
  ).toHaveCount(0)
})

test('rewards the organization already holds are not claimed again', async ({
  page,
}) => {
  const api = await mockApi(page, {
    createdAgoMs: 60_000,
    rewards: ['discord'],
  })

  await page.goto('/onboarding')
  await expect(page.getByText('$2 of $10 in credits earned.')).toBeVisible()
  await expect(
    page.getByRole('link', { name: /Join our Discord/ }),
  ).toContainText('$2 credits added')
  await expect(
    page.getByRole('link', { name: /Follow us on X/ }),
  ).toContainText('+$2 credits')
  expect(api.claims).toEqual([])
})

test('organizations older than 30 days are not offered credits', async ({
  page,
}) => {
  const api = await mockApi(page, {
    createdAgoMs: 60_000,
    organizationAgoMs: 31 * DAY_MS,
  })

  await page.goto('/onboarding')
  await expect(
    page.getByRole('heading', { name: 'Welcome to Appwrite' }),
  ).toBeVisible()
  await expect(
    page.getByRole('link', { name: /Star us on GitHub/ }),
  ).toBeVisible()
  await expect(page.getByText(/in credits/)).toHaveCount(0)
  await expect(
    page.getByRole('link', { name: /Star us on GitHub/ }),
  ).not.toContainText('credits')
  expect(api.claims).toEqual([])
})

test('an existing account is not sent through onboarding', async ({ page }) => {
  const api = await mockApi(page, { createdAgoMs: 30 * DAY_MS })

  await page.goto('/')
  await expect(page).toHaveURL(new RegExp(`/organizations/${ORGANIZATION_ID}`))
  expect(api.onboarding()).toEqual({})
})

test('with the classic onboarding picked, a new account stays on the console', async ({
  page,
}) => {
  const api = await mockApi(page, { createdAgoMs: 60_000, variant: 'current' })

  await page.goto('/')
  await expect(page).toHaveURL(new RegExp(`/organizations/${ORGANIZATION_ID}`))
  expect(api.onboarding()).toEqual({})

  // The sign-up flow does not open, even by its URL.
  await page.goto('/onboarding')
  await expect(page).not.toHaveURL(/\/onboarding/)
  expect(api.onboarding()).toEqual({})
})

test('a claim that fails for a transient reason is retried', async ({
  page,
}) => {
  const api = await mockApi(page, { createdAgoMs: 60_000, failingClaims: 1 })

  await page.goto('/onboarding')
  const github = page.getByRole('link', { name: /Star us on GitHub/ })
  const popup = page.waitForEvent('popup')
  await github.click()
  await (await popup).close()
  await page.evaluate(() => {
    window.dispatchEvent(new Event('blur'))
    window.dispatchEvent(new Event('focus'))
  })

  // The first claim fails; the retry lands without leaving the step.
  await expect(page.getByText('$2 of $10 in credits earned.')).toBeVisible()
  expect(api.claims).toEqual(['github', 'github'])
})

test('finishing a simulation returns to the console, even for a new account', async ({
  page,
}) => {
  await mockApi(page, { createdAgoMs: 60_000 })
  await page.addInitScript(() => {
    const now = new Date().toISOString()
    localStorage.setItem(
      'debug:onboardingSimulation',
      JSON.stringify({
        prefs: {
          startedAt: now,
          step: 'connect',
          projectId: 'demo-storefront',
          path: 'agent',
        },
        scenario: { hasProjects: true, agentConnected: false },
        createdProjects: [],
        rewards: [],
      }),
    )
  })

  await page.goto(`/onboarding?org=${ORGANIZATION_ID}&step=connect`)
  await page.getByRole('button', { name: 'Get started' }).click()

  // The account itself is new, but a finished simulation leaves the flow.
  await expect(page).toHaveURL(new RegExp(`/organizations/${ORGANIZATION_ID}$`))
})

test('the SDK path follows the SDK picked', async ({ page }) => {
  const api = await mockApi(page, {
    createdAgoMs: 60_000,
    resumeAt: 'connect',
  })

  await page.goto('/onboarding?step=connect')
  await page.getByRole('radio', { name: /With the SDKs and API/ }).click()

  // A client SDK by default: no API key to create.
  await expect(
    page.getByRole('heading', { name: 'Install the Web SDK' }),
  ).toBeVisible()
  await expect(page.getByRole('heading', { name: 'Your API key' })).toHaveCount(
    0,
  )

  // A client SDK pings the project.
  await expect(page.getByText('await client.ping()')).toBeVisible()

  // A server SDK brings the key, its own install and one request.
  await page.getByRole('combobox').first().click()
  await page.getByRole('option', { name: 'Python' }).click()
  await expect(
    page.getByRole('heading', { name: 'Install the Python SDK' }),
  ).toBeVisible()
  await expect(page.getByText('pip install appwrite')).toBeVisible()
  await expect(
    page.getByRole('heading', { name: 'Your API key' }),
  ).toBeVisible()
  await expect(
    page.getByRole('heading', { name: 'Your first request' }),
  ).toBeVisible()
  await expect(page.getByText('database = tables_db.create(')).toBeVisible()
  await expect(page.getByText('appwrite init project')).toHaveCount(0)
  await expect.poll(() => api.onboarding().sdk).toBe('python')
})

test('the first prompt is written for the platform picked in it', async ({
  page,
}) => {
  await mockApi(page, { createdAgoMs: 60_000, resumeAt: 'connect' })
  // Copy writes here; a real clipboard is not available headless.
  await page.addInitScript(() => {
    const copies: string[] = []
    Object.defineProperty(window, '__copies', { value: copies })
    navigator.clipboard.writeText = async (text: string) => {
      copies.push(text)
    }
  })
  const copyPrompt = async () => {
    await page.getByRole('button', { name: 'Copy' }).last().click()
    return page.evaluate(() => {
      const copies = (window as unknown as { __copies: string[] }).__copies
      return copies[copies.length - 1]
    })
  }
  const pickPlatform = async (name: string) => {
    await page.getByRole('button', { name: /^Platform/ }).click()
    await page.getByRole('menuitem', { name }).click()
    // The menu fades out; a click on the picker before it is gone closes it.
    await expect(page.getByRole('menu')).toHaveCount(0)
  }

  await page.goto('/onboarding?step=connect')
  await page.getByRole('radio', { name: /With an AI agent/ }).click()

  // TanStack Start by default, deployed on Appwrite Sites.
  await expect(
    page.getByRole('button', { name: 'Platform: TanStack Start' }),
  ).toBeVisible()
  let prompt = await copyPrompt()
  expect(prompt).toContain(
    'Build a team task board with TanStack Start in my Appwrite project',
  )
  expect(prompt).toContain(
    'Deploy it on Appwrite Sites and send me the live URL.',
  )

  // A mobile framework runs in a simulator instead.
  await pickPlatform('Flutter')
  await expect(
    page.getByRole('button', { name: 'Platform: Flutter' }),
  ).toBeVisible()
  prompt = await copyPrompt()
  expect(prompt).toContain(
    'Build a team task board for mobile with Flutter in my Appwrite project',
  )
  expect(prompt).toContain(
    'Run it in a simulator and tell me how to open it on my phone.',
  )
  expect(prompt).not.toContain('Appwrite Sites')

  // The pick stays with the next idea; a blog renders on the server.
  await page.getByRole('tab', { name: 'Blog' }).click()
  await pickPlatform('SvelteKit')
  prompt = await copyPrompt()
  expect(prompt).toContain('Build a blog with SvelteKit in my Appwrite project')
  expect(prompt).toContain('with server-side rendering')

  // "Other" asks for the framework in place, and leaves it to the agent
  // until one is typed.
  await pickPlatform('Other')
  const field = page.getByRole('textbox', { name: 'Your framework' })
  await expect(field).toBeFocused()
  prompt = await copyPrompt()
  expect(prompt).toContain(
    'Build a blog with a framework of your choice in my Appwrite project',
  )
  await field.fill('Remix')
  prompt = await copyPrompt()
  expect(prompt).toContain('Build a blog with Remix in my Appwrite project')
  await page.getByRole('tab', { name: 'Task board' }).click()
  await expect(field).toHaveValue('Remix')

  // Closing the menu with a click elsewhere leaves the field alone. The open
  // menu hides the page from role queries and blocks its clicks, so measure
  // first and click where a person would.
  const heading = await page
    .getByRole('heading', { name: 'Your first prompt' })
    .boundingBox()
  await page.getByRole('button', { name: 'Platform' }).click()
  await expect(page.getByRole('menu')).toBeVisible()
  await page.mouse.click(heading!.x + 4, heading!.y + heading!.height / 2)
  await expect(page.getByRole('menu')).toHaveCount(0)
  await expect(field).not.toBeFocused()
})

test('with activation credits, every step shows them pending and the welcome cards pay nothing', async ({
  page,
}) => {
  await mockApi(page, {
    createdAgoMs: 60_000,
    credits: 'activation',
  })

  // Step 1 mentions them only in the header; its cards earn nothing.
  await page.goto('/onboarding?step=community')
  await expect(
    page.getByRole('status').filter({ hasText: '$10 in credits pending' }),
  ).toBeVisible()
  await expect(page.getByRole('region', { name: 'Credits' })).toHaveCount(0)
  await expect(page.getByText('+$2 credits')).toHaveCount(0)
  await expect(page.getByText(/in credits for each/)).toHaveCount(0)

  // The header keeps them in view on the steps after it.
  await page.getByRole('button', { name: 'Continue' }).click()
  await expect(page.getByRole('heading', { level: 1 })).not.toHaveText(
    'Welcome to Appwrite',
  )
  await expect(page.getByRole('region', { name: 'Credits' })).toHaveCount(0)
  await expect(
    page.getByRole('status').filter({ hasText: '$10 in credits pending' }),
  ).toBeVisible()
})

test('activation credits stay pending on the connect step until the agent connects and the first request lands', async ({
  page,
}) => {
  const api = await mockApi(page, {
    createdAgoMs: 60_000,
    resumeAt: 'connect',
    credits: 'activation',
  })

  await page.goto('/onboarding?step=connect')
  const credits = page.getByRole('region', { name: 'Credits' })
  await expect(credits).toContainText('$10 in credits pending')
  await expect(credits).toContainText('0 of 2 done')

  await expect(credits.getByRole('button')).toHaveCount(0)

  await page.getByRole('radio', { name: /With an AI agent/ }).click()
  await expect(page.getByText('Waiting for your agent')).toBeVisible()
  await expect(page.getByText('Waiting for your first request')).toBeVisible()
  // Two in the checklist, one beside each section.
  await expect(page.getByText('$5 pending', { exact: true })).toHaveCount(4)
  expect(api.claims).toEqual([])

  // The step checks every few seconds: the agent signs in, then builds.
  api.connectAgent()
  await expect(page.getByText('Connected')).toBeVisible({ timeout: 15_000 })
  await expect(credits).toContainText('$5 in credits pending')
  await expect(credits).toContainText('1 of 2 done')
  await expect(page.getByText('$5 added', { exact: true })).toHaveCount(2)
  await expect(page.getByText('$5 pending', { exact: true })).toHaveCount(2)

  api.receiveRequest()
  await expect(page.getByText('Request received')).toBeVisible({
    timeout: 15_000,
  })
  await expect(credits).toContainText('$10 in credits added')
  await expect(credits).toContainText('2 of 2 done')
  await expect(credits.getByRole('button')).toHaveCount(0)
  await expect(page.getByText('$5 added', { exact: true })).toHaveCount(4)
  await expect(
    page.getByRole('status').filter({ hasText: '$10 in credits added' }),
  ).toHaveCount(2)
  expect(api.claims).toEqual(['mcp', 'api'])
})

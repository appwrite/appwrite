import type { Page, Route } from '@playwright/test'
import { expect, test } from './fixtures'
import { env } from './config/env'

/**
 * `/admin` explorer. The Admin API answers only to staff accounts, so the
 * Appwrite API is mocked at the network layer, in every region: Admin calls
 * go to the manager region's host.
 */

const OPERATOR = { $id: 'operator000000000001', name: 'Ops Operator', email: 'operator@appwrite.io' }
const ORG = 'phishorg000000000001'
const PROJECT = 'phishproject00000001'
const OWNER = 'phishowner0000000001'
const STAFF = 'newstaff000000000001'
/** A console user whose password leaked: MFA on, email not verified, one session. */
const VICTIM = 'victim00000000000001'
/** A project Cloud has a block on already: creating another answers 409. */
const BLOCKED_PROJECT = 'blockedproject000001'
/** An organization whose first status update fails, as on a timeout. */
const FLAKY_ORG = 'flakyorg000000000001'

const now = new Date().toISOString()

function user(overrides: Record<string, unknown>) {
  return {
    $createdAt: now,
    $updatedAt: now,
    registration: now,
    status: true,
    labels: [],
    passwordUpdate: now,
    phone: '',
    emailVerification: true,
    phoneVerification: false,
    mfa: false,
    prefs: {},
    targets: [],
    accessedAt: now,
    ...overrides,
  }
}

const organization = {
  $id: ORG,
  $createdAt: now,
  $updatedAt: now,
  name: 'Personal projects',
  total: 1,
  prefs: {},
  billingPlan: 'tier-0',
  status: 'active',
  projects: [PROJECT],
  markedForDeletion: false,
}

const owner = {
  $id: 'membership1',
  $createdAt: now,
  $updatedAt: now,
  userId: OWNER,
  userName: 'Mallory Phisher',
  userEmail: 'mallory@example.com',
  teamId: ORG,
  teamName: 'Personal projects',
  invited: now,
  joined: now,
  confirm: true,
  mfa: false,
  roles: ['owner'],
}

const accomplice = {
  ...owner,
  $id: 'membership2',
  userId: 'accomplice0000000001',
  userName: 'Eve Accomplice',
  userEmail: 'eve@example.com',
  roles: ['developer'],
}

const project = {
  $id: PROJECT,
  $createdAt: now,
  $updatedAt: now,
  name: 'Secure login portal',
  teamId: ORG,
  region: 'fra',
  status: 'active',
  labels: [],
  blocks: [],
}

/**
 * Block all: an SEO backlink network of one-project free organizations, a
 * paying organization the same link caught, and a project and an account
 * that are blocked already.
 */
const SEO_ORG = 'seoorg00000000000001'
const PAID_ORG = 'paidorg0000000000001'
const SEO_PROJECT = 'seoproject0000000001'
const FLAKY_PROJECT = 'flakyproject00000001'
const SEO_OWNER = 'seoowner000000000001'
const FLAKY_OWNER = 'flakyowner0000000001'
const BLOCKED_OWNER = 'blockedowner00000001'
const hoursAgo = (hours: number) => new Date(Date.now() - hours * 3_600_000).toISOString()
const DIRECTORY = {
  organizations: [
    { ...organization, $id: SEO_ORG, $createdAt: hoursAgo(7), name: 'Menuiserie Lyon', projects: [SEO_PROJECT] },
    { ...organization, $id: FLAKY_ORG, $createdAt: hoursAgo(8), name: 'Pompe à chaleur Rhône', projects: [FLAKY_PROJECT] },
    {
      ...organization,
      $id: PAID_ORG,
      $createdAt: hoursAgo(24 * 400),
      name: 'Atelier Meubles Bois',
      billingPlan: 'tier-1',
      total: 3,
      projects: [],
    },
  ],
  projects: [
    {
      ...project,
      $id: SEO_PROJECT,
      $createdAt: hoursAgo(7),
      name: 'menuiserie-lyon-porte-de-garage',
      teamId: SEO_ORG,
      pingedAt: hoursAgo(6),
    },
    {
      ...project,
      $id: FLAKY_PROJECT,
      $createdAt: hoursAgo(8),
      name: 'pompe-a-chaleur-guide',
      teamId: FLAKY_ORG,
      blocks: [{ $id: 'block9', projectId: FLAKY_PROJECT, resourceType: 'projects', resourceId: '', mode: 'full' }],
    },
  ],
  users: [
    user({ $id: OWNER, name: 'Mallory Phisher', email: 'mallory@example.com' }),
    user({
      $id: SEO_OWNER,
      name: 'Présence Lyon',
      email: 'presence@menuiserie-a-lyon.fr',
      emailVerification: false,
      registration: hoursAgo(7),
      accessedAt: hoursAgo(6),
    }),
    user({
      $id: FLAKY_OWNER,
      name: 'Contact PAC',
      email: 'contact@pac-rhone.fr',
      registration: hoursAgo(8),
      accessedAt: hoursAgo(8),
    }),
    user({
      $id: BLOCKED_OWNER,
      name: 'Backlinks FR',
      email: 'seo@backlinks-fr.fr',
      status: false,
      registration: hoursAgo(24 * 30),
      accessedAt: hoursAgo(24 * 29),
    }),
  ] as (ReturnType<typeof user> & { $id: string })[],
}

/** An invoice whose retries ran out, and one that was paid. */
const UNPAID_INVOICE = {
  $id: 'unpaidinvoice0000001',
  $createdAt: now,
  $updatedAt: now,
  teamId: ORG,
  plan: 'tier-1',
  amount: 25,
  grossAmount: 25,
  creditsUsed: 0,
  currency: 'USD',
  from: now,
  to: now,
  dueAt: now,
  status: 'failed',
  lastError: 'Your card was declined.',
}
const PAID_INVOICE = { ...UNPAID_INVOICE, $id: 'paidinvoice000000001', status: 'succeeded', lastError: '' }

type Call = {
  method: string
  path: string
  /** The decoded query string. */
  query: string
  body: Record<string, unknown>
  project: string
  impersonate: string
}

function corsHeaders(route: Route): Record<string, string> {
  const request = route.request()
  return {
    'access-control-allow-origin': request.headers()['origin'] ?? '*',
    'access-control-allow-credentials': 'true',
    'access-control-allow-methods': 'GET,POST,PUT,PATCH,DELETE,OPTIONS',
    'access-control-allow-headers':
      request.headers()['access-control-request-headers'] ?? '*',
  }
}

function threat(id: string, resourceId: string, description = `Phishing page on ${resourceId}`) {
  return {
    $id: id,
    $createdAt: now,
    $updatedAt: now,
    projectId: PROJECT,
    teamId: ORG,
    userId: OWNER,
    region: 'fra',
    resourceType: 'sites',
    resourceId,
    resourceCreatedAt: now,
    type: 'phishing',
    status: 'open',
    description,
    createdBy: 'scanner',
    hashSignature: '',
    analysisFiles: [],
  }
}

/** Analysis writes findings far longer than the 255 chars an organization block keeps. */
const LONG_FINDING = `Phishing page on bank-login. ${'The page copies a bank sign-in form and posts the credentials to a third-party host. '.repeat(6)}`

const THREATS = [threat('threat1', 'bank-login', LONG_FINDING), threat('threat2', 'wallet-login')]

async function mockAppwriteApi(
  page: Page,
  calls: Call[],
  { staff = true, plan = 'tier-0' }: { staff?: boolean; plan?: string } = {},
) {
  const team = { ...organization, billingPlan: plan }
  let flakyOrgAttempts = 0
  const victimState = { signedOut: false, mfaOff: false, verified: false }
  const apiHost = new URL(env.VITE_APPWRITE_ENDPOINT).hostname
  await page.route(
    (url) => url.hostname === apiHost || url.hostname.endsWith(`.${apiHost}`),
    async (route) => {
      const request = route.request()
      const headers = corsHeaders(route)
      if (request.method() === 'OPTIONS') {
        await route.fulfill({ status: 204, headers })
        return
      }
      const json = (status: number, body: unknown) =>
        route.fulfill({
          status,
          headers: { ...headers, 'content-type': 'application/json' },
          body: JSON.stringify(body),
        })

      const url = new URL(request.url())
      const path = url.pathname.replace(/^\/v1/, '')
      const method = request.method()
      calls.push({
        method,
        path,
        query: decodeURIComponent(url.search),
        body: JSON.parse(request.postData() || '{}'),
        project: request.headers()['x-appwrite-project'] ?? '',
        impersonate: request.headers()['x-appwrite-impersonate-user-id'] ?? '',
      })

      const account = user({ ...OPERATOR, impersonator: staff })
      if (path === '/account') return json(200, account)
      // A prefs update answers with the whole account, or the Console asks to
      // verify the email again.
      if (path === '/account/prefs') return json(200, method === 'GET' ? {} : account)
      if (path === '/admin/threats') return json(200, { total: THREATS.length, threats: THREATS })
      if (path === '/manager/users/status' && method === 'PATCH') {
        return json(200, user({ $id: OWNER, name: 'Mallory Phisher', status: false }))
      }
      if (path === '/manager/organizations/status' && method === 'PATCH') {
        // Like Cloud: the reason is `Text(255)`.
        if (Array.from(JSON.parse(request.postData() || '{}').reason ?? '').length > 255) {
          return json(400, {
            message: 'Invalid `reason` param: Value must be a valid string and no longer than 255 chars',
            code: 400,
            type: 'general_argument_invalid',
            version: '1.0',
          })
        }
        if (JSON.parse(request.postData() || '{}').teamId === FLAKY_ORG && ++flakyOrgAttempts === 1) {
          return json(503, {
            message: 'The server is busy. Try again.',
            code: 503,
            type: 'general_server_error',
            version: '1.0',
          })
        }
        return json(200, { ...organization, status: 'blocked' })
      }
      const one = THREATS.find((t) => path === `/admin/threats/${t.$id}`)
      if (one && method === 'GET') return json(200, one)
      const status = THREATS.find((t) => path === `/admin/threats/${t.$id}/status`)
      if (status && method === 'PATCH') return json(200, { ...status, ...JSON.parse(request.postData() || '{}') })
      if (path === '/users' && method === 'GET') {
        const search = decodeURIComponent(url.search)
        const named = DIRECTORY.users.filter((u) => search.includes(u.$id))
        if (search.includes('"$id"') && named.length) return json(200, { total: named.length, users: named })
        if (search.includes('impersonator')) return json(200, { total: 1, users: [account] })
        return json(200, { total: 1, users: [user({ $id: STAFF, name: 'Dana Okafor', email: 'dana@example.com' })] })
      }
      if (path === `/users/${STAFF}` && method === 'GET') {
        return json(200, user({ $id: STAFF, name: 'Dana Okafor', email: 'dana@example.com' }))
      }
      // Cloud lists a console user's organizations only through its
      // organizations API.
      if (path === '/teams' && method === 'GET') {
        return json(403, {
          message: 'For console projects, please use the organizations API.',
          code: 403,
          type: 'general_access_forbidden',
          version: '1.0',
        })
      }
      if (path === '/organizations' && method === 'GET') {
        return json(200, { total: 1, teams: [team] })
      }
      if (path === `/teams/${ORG}/memberships` && method === 'GET') {
        return json(200, {
          total: 1,
          memberships: [{ ...owner, $id: 'membership3', userId: STAFF, userName: 'Dana Okafor' }],
        })
      }
      if (path === `/admin/users/${STAFF}/impersonator` && method === 'PATCH') {
        return json(200, user({ $id: STAFF, name: 'Dana Okafor', email: 'dana@example.com', impersonator: true }))
      }
      if (path === '/admin/organizations' && method === 'GET') {
        const search = decodeURIComponent(url.search)
        if (search.includes('"$id"')) {
          const named = [team, ...DIRECTORY.organizations].filter((t) => search.includes(t.$id))
          return json(200, { total: named.length, teams: named })
        }
        return json(200, { total: 1, teams: [team] })
      }
      const listed = DIRECTORY.organizations.find((t) => path === `/admin/organizations/${t.$id}/projects`)
      if (listed) {
        const search = decodeURIComponent(url.search)
        const projects = DIRECTORY.projects.filter((p) => p.teamId === listed.$id && search.includes(p.$id))
        return json(200, { total: projects.length, projects })
      }
      if (path === `/admin/organizations/${ORG}`) return json(200, team)
      if (path === `/admin/organizations/${ORG}/memberships` && method === 'POST') {
        return json(201, {
          ...owner,
          $id: 'membership3',
          userId: STAFF,
          userName: 'Dana Okafor',
          userEmail: 'dana@example.com',
          roles: JSON.parse(request.postData() || '{}').roles,
        })
      }
      if (path === `/admin/organizations/${ORG}/memberships/membership2` && method === 'PATCH') {
        return json(200, { ...accomplice, roles: JSON.parse(request.postData() || '{}').roles })
      }
      const victim = user({
        $id: VICTIM,
        name: 'Sam Rivera',
        email: 'sam@example.com',
        mfa: !victimState.mfaOff,
        emailVerification: victimState.verified,
      })
      if (path === `/users/${VICTIM}` && method === 'GET') return json(200, victim)
      // Read as the user, like the Console's Sessions section.
      if (path === '/account/sessions' && method === 'GET') {
        const sessions =
          request.headers()['x-appwrite-impersonate-user-id'] === VICTIM && !victimState.signedOut
            ? [{ $id: 'session1', $createdAt: now, userId: VICTIM, provider: 'email', ip: '203.0.113.10', clientName: 'Chrome', osName: 'Windows', countryName: 'Netherlands' }]
            : []
        return json(200, { total: sessions.length, sessions })
      }
      const leaked = [SEO_OWNER, FLAKY_OWNER].find((id) => path === `/admin/users/${id}/password`)
      if (leaked && method === 'DELETE') {
        // The first try on one account fails, as on a timeout.
        if (leaked === FLAKY_OWNER && calls.filter((c) => c.path === path).length === 1)
          return json(500, { message: 'The server is busy. Try again.', code: 500, type: 'general_unknown' })
        return json(200, user({ $id: leaked }))
      }
      if (path === `/admin/users/${VICTIM}/password` && method === 'DELETE') {
        victimState.signedOut = true
        return json(200, victim)
      }
      if (path === `/admin/users/${VICTIM}/sessions` && method === 'DELETE') {
        victimState.signedOut = true
        await route.fulfill({ status: 204, headers })
        return
      }
      if (path === `/admin/users/${VICTIM}/mfa` && method === 'DELETE') {
        victimState.mfaOff = true
        victimState.signedOut = true
        return json(200, { ...victim, mfa: false })
      }
      if (path === `/admin/users/${VICTIM}/email-verification` && method === 'PATCH') {
        victimState.verified = JSON.parse(request.postData() || '{}').emailVerification === true
        return json(200, { ...victim, emailVerification: victimState.verified })
      }
      if (path === '/admin/notifications' && method === 'POST') {
        await route.fulfill({ status: 204, headers })
        return
      }
      if (path === `/admin/organizations/${ORG}/memberships`) {
        return json(200, { total: 2, memberships: [owner, accomplice] })
      }
      if (path === `/admin/organizations/${ORG}/projects`) {
        return json(200, { total: 1, projects: [project] })
      }
      if (path === '/admin/credits' && method === 'POST') {
        return json(201, { $id: 'credit1', teamId: ORG, credits: 50, total: 50, status: 'active' })
      }
      if (path === '/admin/invoices' && method === 'GET') {
        return json(200, { total: 2, invoices: [UNPAID_INVOICE, PAID_INVOICE] })
      }
      if (path === `/admin/invoices/${UNPAID_INVOICE.$id}` && method === 'GET') {
        return json(200, UNPAID_INVOICE)
      }
      if (path === `/admin/invoices/${UNPAID_INVOICE.$id}/status` && method === 'PATCH') {
        return json(200, { ...UNPAID_INVOICE, status: 'cancelled' })
      }
      if (path === '/admin/blocks' && method === 'GET') return json(200, { total: 0, blocks: [] })
      if (path === '/admin/blocks' && method === 'POST') {
        if (JSON.parse(request.postData() || '{}').projectId === BLOCKED_PROJECT) {
          return json(409, {
            message: `Project '${BLOCKED_PROJECT}' already has a block on projects. Delete it to place another.`,
            code: 409,
            type: 'block_resource_already_exists',
            version: '1.0',
          })
        }
        return json(201, { $id: 'block1', projectId: PROJECT, resourceType: 'sites' })
      }
      if (path === '/sites' && method === 'GET') {
        return json(200, {
          total: 1,
          sites: [{ $id: 'bank-login', $createdAt: now, name: 'Bank login', framework: 'other', enabled: true }],
        })
      }
      return json(404, {
        message: 'Not found',
        code: 404,
        type: 'general_route_not_found',
        version: '1.0',
      })
    },
  )
}

test.describe('admin explorer (mocked API)', () => {
  test('a link opens Grant credits prefilled and grants on confirm', async ({ page }) => {
    const calls: Call[] = []
    await mockAppwriteApi(page, calls)

    await page.goto(
      `/admin/organizations/${ORG}?action=credit&amount=50&reason=${encodeURIComponent('Outage on Dec 8')}`,
      { waitUntil: 'domcontentloaded' },
    )

    const dialog = page.getByRole('dialog', { name: 'Grant credits' })
    await expect(dialog).toBeVisible()
    await expect(dialog.getByLabel('Amount (USD)')).toHaveValue('50')
    await expect(dialog.getByLabel('Reason')).toHaveValue('Outage on Dec 8')

    await dialog.getByRole('button', { name: 'Grant $50.00' }).click()

    await expect(dialog).toBeHidden()
    await expect(page).not.toHaveURL(/action=/)
    const grant = calls.find((c) => c.method === 'POST' && c.path === '/admin/credits')
    expect(grant?.body).toMatchObject({ teamId: ORG, credits: 50, reason: 'Outage on Dec 8' })
    expect(grant?.impersonate).toBe('')
  })

  test('cancels an unpaid invoice from its row, and offers it for no paid one', async ({ page }) => {
    const calls: Call[] = []
    await mockAppwriteApi(page, calls)

    await page.goto(`/admin/organizations/${ORG}?section=invoices`, { waitUntil: 'domcontentloaded' })

    await page.getByRole('row').filter({ hasText: PAID_INVOICE.$id }).click({ button: 'right' })
    await expect(page.getByRole('menuitem', { name: 'Refund' })).toBeVisible()
    await expect(page.getByRole('menuitem', { name: 'Cancel invoice' })).toHaveCount(0)
    await page.keyboard.press('Escape')

    await page.getByRole('row').filter({ hasText: UNPAID_INVOICE.$id }).click({ button: 'right' })
    await page.getByRole('menuitem', { name: 'Cancel invoice' }).click()

    const dialog = page.getByRole('dialog', { name: 'Cancel invoice' })
    const confirm = dialog.getByRole('button', { name: 'Cancel invoice' })
    await expect(dialog.getByLabel('Invoice ID')).toHaveValue(UNPAID_INVOICE.$id)
    await expect(confirm).toBeDisabled()
    await dialog.getByLabel('Reason').fill('SUP-90')
    await confirm.click()

    await expect(dialog).toBeHidden()
    const cancel = calls.find((c) => c.method === 'PATCH' && c.path === `/admin/invoices/${UNPAID_INVOICE.$id}/status`)
    expect(cancel?.body).toEqual({ status: 'cancelled', reason: 'SUP-90' })
  })

  test("lists a project's sites as its owner and blocks one", async ({ page }) => {
    const calls: Call[] = []
    await mockAppwriteApi(page, calls)

    await page.goto(
      `/admin/projects/${PROJECT}?organizationId=${ORG}&section=resources&kind=sites`,
      { waitUntil: 'domcontentloaded' },
    )

    await expect(page.getByRole('cell', { name: /Bank login/ })).toBeVisible()
    const list = calls.find((c) => c.method === 'GET' && c.path === '/sites')
    expect(list).toMatchObject({ project: PROJECT, impersonate: OWNER })

    await page.getByRole('button', { name: 'site actions' }).click()
    await page.getByRole('menuitem', { name: 'Block site' }).click()

    const dialog = page.getByRole('dialog', { name: 'Block resources' })
    // The resource the menu picked, shown in the dialog's resource picker.
    await expect(dialog.getByRole('combobox', { name: 'Resource', exact: true })).toContainText('bank-login')
    await dialog.getByRole('button', { name: 'Block', exact: true }).click()

    await expect(dialog).toBeHidden()
    const block = calls.find((c) => c.method === 'POST' && c.path === '/admin/blocks')
    expect(block?.body).toMatchObject({
      projectId: PROJECT,
      resourceType: 'sites',
      resourceId: 'bank-login',
    })
  })

  test('lists staff and adds a console user from a link', async ({ page }) => {
    const calls: Call[] = []
    await mockAppwriteApi(page, calls)

    await page.goto(`/admin/staff?action=staff&userId=${STAFF}`, {
      waitUntil: 'domcontentloaded',
    })

    const dialog = page.getByRole('dialog', { name: 'Add staff' })
    await expect(dialog.getByText('Dana Okafor')).toBeVisible()
    await dialog.getByRole('button', { name: 'Add to staff' }).click()

    await expect(dialog).toBeHidden()
    await expect(page.getByRole('cell', { name: /Ops Operator/ })).toBeVisible()
    const grant = calls.find(
      (c) => c.method === 'PATCH' && c.path === `/admin/users/${STAFF}/impersonator`,
    )
    expect(grant?.body).toMatchObject({ impersonator: true })
  })

  test('a link opens Add member prefilled and adds the user without an invitation', async ({ page }) => {
    const calls: Call[] = []
    await mockAppwriteApi(page, calls)

    await page.goto(
      `/admin/organizations/${ORG}?section=members&action=member&userId=${STAFF}&value=owner&reason=${encodeURIComponent('Ticket 4821')}`,
      { waitUntil: 'domcontentloaded' },
    )

    const dialog = page.getByRole('dialog', { name: 'Add member' })
    await expect(dialog.getByText('Dana Okafor')).toBeVisible()
    await expect(dialog.getByRole('checkbox', { name: /^Owner/ })).toBeChecked()
    await expect(dialog.getByRole('checkbox', { name: /^Developer/ })).not.toBeChecked()
    await expect(dialog.getByLabel('Reason')).toHaveValue('Ticket 4821')
    await dialog.getByRole('button', { name: 'Add member' }).click()

    await expect(dialog).toBeHidden()
    await expect(page.getByText('Dana Okafor added to Personal projects')).toBeVisible()
    const add = calls.find(
      (c) => c.method === 'POST' && c.path === `/admin/organizations/${ORG}/memberships`,
    )
    expect(add?.body).toEqual({ userId: STAFF, roles: ['owner'], reason: 'Ticket 4821' })
    expect(add?.impersonate).toBe('')
  })

  test("updates a member's roles from the members list", async ({ page }) => {
    const calls: Call[] = []
    await mockAppwriteApi(page, calls)

    await page.goto(`/admin/organizations/${ORG}?section=members`, {
      waitUntil: 'domcontentloaded',
    })

    await page
      .getByRole('row', { name: /Eve Accomplice/ })
      .getByRole('button', { name: 'user actions' })
      .click()
    await page.getByRole('menuitem', { name: 'Update roles' }).click()

    const dialog = page.getByRole('dialog', { name: 'Update roles' })
    await expect(dialog.getByRole('checkbox', { name: /^Developer/ })).toBeChecked()
    // The reason is required: Cloud refuses a change without one.
    await expect(dialog.getByRole('button', { name: 'Update' })).toBeDisabled()
    await dialog.getByRole('checkbox', { name: /^Billing/ }).click()
    await dialog.getByLabel('Reason').fill('Ticket 4822')
    await dialog.getByRole('button', { name: 'Update' }).click()

    await expect(dialog).toBeHidden()
    const update = calls.find(
      (c) => c.method === 'PATCH' && c.path === `/admin/organizations/${ORG}/memberships/membership2`,
    )
    expect(update?.body).toEqual({ roles: ['developer', 'billing'], reason: 'Ticket 4822' })
  })

  test("lists a user's organizations and roles as the user", async ({ page }) => {
    const calls: Call[] = []
    await mockAppwriteApi(page, calls)

    await page.goto(`/admin/users/${STAFF}?section=organizations`, { waitUntil: 'domcontentloaded' })

    await expect(page.getByRole('cell', { name: /Personal projects/ })).toBeVisible()
    await expect(page.getByRole('cell', { name: 'owner', exact: true })).toBeVisible()
    const list = calls.find((c) => c.method === 'GET' && c.path === '/organizations')
    expect(list).toMatchObject({ project: 'console', impersonate: STAFF })
    expect(calls.some((c) => c.method === 'GET' && c.path === '/teams')).toBe(false)
  })

  test('adds a user to an organization from their page', async ({ page }) => {
    const calls: Call[] = []
    await mockAppwriteApi(page, calls)

    await page.goto(`/admin/users/${STAFF}?action=member`, { waitUntil: 'domcontentloaded' })

    const dialog = page.getByRole('dialog', { name: 'Add to organization' })
    await expect(dialog.getByText('Dana Okafor')).toBeVisible()
    // The organization picker: search it by ID, then pick the match.
    const organization = dialog.getByRole('combobox', { name: 'Organization', exact: true })
    await organization.click()
    await page.getByPlaceholder('Name or organization ID').fill(ORG)
    await page.getByRole('option', { name: /Personal projects/ }).first().click()
    await expect(organization).toContainText('Personal projects')
    await dialog.getByLabel('Reason').fill('Ticket 4823')
    await dialog.getByRole('button', { name: 'Add', exact: true }).click()

    await expect(dialog).toBeHidden()
    const add = calls.find(
      (c) => c.method === 'POST' && c.path === `/admin/organizations/${ORG}/memberships`,
    )
    expect(add?.body).toEqual({ userId: STAFF, roles: ['developer'], reason: 'Ticket 4823' })
  })

  test('sends a notification to a console user', async ({ page }) => {
    const calls: Call[] = []
    await mockAppwriteApi(page, calls)

    await page.goto(`/admin/users/${STAFF}`, { waitUntil: 'domcontentloaded' })
    await page.getByRole('button', { name: 'Actions' }).click()
    await page.getByRole('menuitem', { name: 'Send notification' }).click()

    const dialog = page.getByRole('dialog', { name: 'Send notification' })
    await expect(dialog.getByText('Dana Okafor')).toBeVisible()
    await dialog.getByLabel('Type').click()
    await page.getByRole('option', { name: 'Warning' }).click()
    await dialog.getByLabel('Title').fill('Your site is back online')
    await dialog.getByLabel('Message').fill('We lifted the block on bank-login after your review.')
    await dialog.getByLabel('Reason').fill('Ticket 4824')
    await dialog.getByRole('button', { name: 'Send', exact: true }).click()

    await expect(dialog).toBeHidden()
    await expect(page.getByText('Notification sent')).toBeVisible()
    const send = calls.find((c) => c.method === 'POST' && c.path === '/admin/notifications')
    expect(send?.body).toEqual({
      userId: STAFF,
      title: 'Your site is back online',
      body: 'We lifted the block on bank-login after your review.',
      type: 'warning',
      reason: 'Ticket 4824',
    })
    expect(send?.impersonate).toBe('')
  })

  test("deletes a leaked password from a link and signs the user out", async ({ page }) => {
    const calls: Call[] = []
    await mockAppwriteApi(page, calls)

    await page.goto(`/admin/users/${VICTIM}?action=password&reason=Credential%20stuffing`, {
      waitUntil: 'domcontentloaded',
    })

    const dialog = page.getByRole('dialog', { name: 'Delete password' })
    await expect(dialog.getByText('Sam Rivera')).toBeVisible()
    await expect(dialog.getByLabel('Reason')).toHaveValue('Credential stuffing')
    await dialog.getByRole('button', { name: 'Delete password', exact: true }).click()

    await expect(dialog).toBeHidden()
    await expect(page.getByText('Password deleted')).toBeVisible()
    const remove = calls.find((c) => c.method === 'DELETE' && c.path === `/admin/users/${VICTIM}/password`)
    expect(remove?.body).toEqual({ reason: 'Credential stuffing' })
    expect(remove?.impersonate).toBe('')
  })

  test('deletes several leaked passwords from one link and retries what failed', async ({ page }) => {
    const calls: Call[] = []
    await mockAppwriteApi(page, calls)
    const reason = 'Account takeover (credential-stuffing, flagged 2026-12-26)'

    await page.goto(
      `/admin/blocks?action=password&users=${SEO_OWNER},${FLAKY_OWNER},${BLOCKED_OWNER},gone0000000000000001&reason=${encodeURIComponent(reason)}`,
      { waitUntil: 'domcontentloaded' },
    )

    const dialog = page.getByRole('dialog', { name: 'Delete passwords' })
    await expect(dialog.getByText('presence@menuiserie-a-lyon.fr', { exact: false })).toBeVisible()
    await expect(dialog.getByText('Not found: skipped.')).toBeVisible()
    await dialog.getByRole('checkbox', { name: `Account ${BLOCKED_OWNER}` }).click()
    await dialog.getByRole('button', { name: 'Delete 2 passwords' }).click()

    await expect(page.getByText('1 of 2 failed. The rest are done; confirm again to retry.')).toBeVisible()
    await expect(dialog.getByRole('checkbox', { name: `Account ${SEO_OWNER}` })).toBeDisabled()
    await dialog.getByRole('button', { name: 'Retry' }).click()

    await expect(page.getByText('Deleted 2 passwords')).toBeVisible()
    await expect(dialog).toBeHidden()
    // The retry covers only the account that failed.
    const removes = calls.filter((c) => c.method === 'DELETE')
    expect(removes.map((c) => c.path)).toEqual([
      `/admin/users/${SEO_OWNER}/password`,
      `/admin/users/${FLAKY_OWNER}/password`,
      `/admin/users/${FLAKY_OWNER}/password`,
    ])
    expect(removes.every((c) => c.body.reason === reason)).toBe(true)
  })

  test('signs a user out everywhere from their sessions', async ({ page }) => {
    const calls: Call[] = []
    await mockAppwriteApi(page, calls)

    await page.goto(`/admin/users/${VICTIM}?section=sessions`, { waitUntil: 'domcontentloaded' })
    await expect(page.getByText('203.0.113.10')).toBeVisible()
    await page.getByRole('button', { name: 'Sign out everywhere' }).click()

    const dialog = page.getByRole('dialog', { name: 'Sign out everywhere' })
    const confirm = dialog.getByRole('button', { name: 'Sign out', exact: true })
    // Cloud requires a reason for the audit log.
    await expect(confirm).toBeDisabled()
    await dialog.getByLabel('Reason').fill('Ticket 4825')
    await confirm.click()

    await expect(dialog).toBeHidden()
    await expect(page.getByText('No active sessions')).toBeVisible()
    await expect(page.getByRole('button', { name: 'Sign out everywhere' })).toBeHidden()
    const remove = calls.find((c) => c.method === 'DELETE' && c.path === `/admin/users/${VICTIM}/sessions`)
    expect(remove?.body).toEqual({ reason: 'Ticket 4825' })
  })

  test("starts a firewall rule from a session's address", async ({ page }) => {
    const calls: Call[] = []
    await mockAppwriteApi(page, calls)

    await page.goto(`/admin/users/${VICTIM}?section=sessions`, { waitUntil: 'domcontentloaded' })
    await page.getByRole('row').filter({ hasText: '203.0.113.10' }).click({ button: 'right' })
    await page.getByRole('menuitem', { name: 'Create firewall rule' }).click()

    // Only new sign-ups: people already on the address keep the Console.
    const drawer = page.getByRole('dialog', { name: 'Create Console rule' })
    await expect(drawer.getByLabel('Name')).toHaveValue('Block sign-ups from 203.0.113.10')
    await expect(drawer.getByPlaceholder('e.g. /v1/account')).toHaveValue('/v1/account')
    expect(calls.filter((c) => c.method === 'POST' && c.path.startsWith('/admin/waf/rules'))).toHaveLength(0)
  })

  test('turns off MFA from the Actions menu', async ({ page }) => {
    const calls: Call[] = []
    await mockAppwriteApi(page, calls)

    // Load Sessions first, so its list is cached while the operator acts from Overview.
    await page.goto(`/admin/users/${VICTIM}?section=sessions`, { waitUntil: 'domcontentloaded' })
    await expect(page.getByText('203.0.113.10')).toBeVisible()
    await page.getByRole('button', { name: 'Overview', exact: true }).click()
    await expect(page.getByText('sam@example.com')).toBeVisible()
    await page.getByRole('button', { name: 'Actions' }).click()
    await page.getByRole('menuitem', { name: 'Account security' }).click()
    await page.getByRole('menuitem', { name: 'Turn off MFA' }).click()

    const dialog = page.getByRole('dialog', { name: 'Turn off MFA' })
    await dialog.getByLabel('Reason').fill('Lost phone, identity checked on a call')
    await dialog.getByRole('button', { name: 'Turn off MFA', exact: true }).click()

    await expect(dialog).toBeHidden()
    await expect(page.getByText('MFA turned off')).toBeVisible()
    const remove = calls.find((c) => c.method === 'DELETE' && c.path === `/admin/users/${VICTIM}/mfa`)
    expect(remove?.body).toEqual({ reason: 'Lost phone, identity checked on a call' })

    // MFA is off now, so the menu no longer offers it.
    await page.getByRole('button', { name: 'Actions' }).click()
    await page.getByRole('menuitem', { name: 'Account security' }).click()
    await expect(page.getByRole('menuitem', { name: 'Delete password' })).toBeVisible()
    await expect(page.getByRole('menuitem', { name: 'Turn off MFA' })).toBeHidden()
    await page.keyboard.press('Escape')
    await page.keyboard.press('Escape')

    // Turning off MFA also signed the user out; the cached Sessions list must not show the old session.
    await page.getByRole('button', { name: 'Sessions', exact: true }).click()
    await expect(page.getByText('No active sessions')).toBeVisible()
    await expect(page.getByText('203.0.113.10')).toBeHidden()
  })

  test("marks a user's email verified", async ({ page }) => {
    const calls: Call[] = []
    await mockAppwriteApi(page, calls)

    await page.goto(`/admin/users/${VICTIM}`, { waitUntil: 'domcontentloaded' })
    await expect(page.getByText('· not verified')).toBeVisible()
    await page.getByRole('button', { name: 'Actions' }).click()
    await page.getByRole('menuitem', { name: 'Account security' }).click()
    await page.getByRole('menuitem', { name: 'Mark email verified' }).click()

    const dialog = page.getByRole('dialog', { name: 'Mark email verified' })
    await expect(dialog.getByText('sam@example.com')).toBeVisible()
    await dialog.getByLabel('Reason').fill('Verification emails bounce')
    await dialog.getByRole('button', { name: 'Mark verified', exact: true }).click()

    await expect(dialog).toBeHidden()
    await expect(page.getByText('· verified')).toBeVisible()
    const update = calls.find(
      (c) => c.method === 'PATCH' && c.path === `/admin/users/${VICTIM}/email-verification`,
    )
    expect(update?.body).toEqual({ emailVerification: true, reason: 'Verification emails bounce' })

    // Now verified, the menu offers the opposite.
    await page.getByRole('button', { name: 'Actions' }).click()
    await page.getByRole('menuitem', { name: 'Account security' }).click()
    await expect(page.getByRole('menuitem', { name: 'Mark email verified' })).toBeHidden()
    await page.getByRole('menuitem', { name: 'Mark email not verified' }).click()

    const undo = page.getByRole('dialog', { name: 'Mark email not verified' })
    await undo.getByLabel('Reason').fill('Marked by mistake')
    await undo.getByRole('button', { name: 'Mark not verified', exact: true }).click()

    await expect(undo).toBeHidden()
    await expect(page.getByText('· not verified')).toBeVisible()
    const unverify = calls
      .filter((c) => c.method === 'PATCH' && c.path === `/admin/users/${VICTIM}/email-verification`)
      .at(-1)
    expect(unverify?.body).toEqual({ emailVerification: false, reason: 'Marked by mistake' })
  })

  test('resolves the picked threats in one go', async ({ page }) => {
    const calls: Call[] = []
    await mockAppwriteApi(page, calls)

    await page.goto('/admin/threats', { waitUntil: 'domcontentloaded' })

    await page.getByRole('checkbox', { name: 'Select every row on this page' }).click()
    const bulk = page.getByRole('toolbar', { name: 'Bulk actions' })
    await expect(bulk.getByText('2 threats selected')).toBeVisible()
    await bulk.getByRole('button', { name: 'Resolve', exact: true }).click()

    await expect(page.getByText('2 threats resolved')).toBeVisible()
    const updates = calls.filter((c) => c.method === 'PATCH' && c.path.endsWith('/status'))
    expect(updates.map((c) => c.path).sort()).toEqual([
      '/admin/threats/threat1/status',
      '/admin/threats/threat2/status',
    ])
    expect(updates.every((c) => c.body.status === 'resolved')).toBe(true)
  })

  test('blocks the members, project and organization of a threat, then resolves it', async ({ page }) => {
    const calls: Call[] = []
    await mockAppwriteApi(page, calls)

    await page.goto('/admin/threats', { waitUntil: 'domcontentloaded' })

    await page.getByRole('row', { name: /bank-login/ }).getByRole('button', { name: 'Block and resolve' }).click()
    const dialog = page.getByRole('dialog', { name: 'Block and resolve' })
    await expect(dialog.getByRole('checkbox', { name: 'Mallory Phisher' })).toBeChecked()
    await expect(dialog.getByRole('checkbox', { name: 'Eve Accomplice' })).toBeChecked()
    await expect(dialog.getByRole('checkbox', { name: 'Accounts' })).toBeChecked()
    await expect(dialog.getByRole('checkbox', { name: 'Project' })).toBeChecked()
    await expect(dialog.getByRole('checkbox', { name: 'Organization' })).toBeChecked()
    await expect(dialog.getByRole('checkbox', { name: 'This site only' })).not.toBeChecked()
    // A free organization blocks without the paying-customer warning.
    await expect(dialog.getByText(/pays for/)).toBeHidden()
    // Spare one member: the group shows a partial pick.
    await dialog.getByRole('checkbox', { name: 'Eve Accomplice' }).click()
    await expect(dialog.getByRole('checkbox', { name: 'Accounts' })).toHaveAttribute('data-state', 'indeterminate')
    await dialog.getByRole('button', { name: 'Block and resolve' }).click()

    await expect(page.getByText('1 threat blocked and resolved')).toBeVisible()
    const accounts = calls.filter((c) => c.method === 'PATCH' && c.path === '/manager/users/status')
    expect(accounts.map((c) => c.body)).toEqual([expect.objectContaining({ userId: OWNER, status: false })])
    const org = calls.find((c) => c.method === 'PATCH' && c.path === '/manager/organizations/status')
    expect(org?.body).toMatchObject({ teamId: ORG, status: false })
    // The organization keeps the finding cut to 255 chars; the project block keeps all of it.
    expect(org?.body.reason).toHaveLength(255)
    expect(LONG_FINDING.startsWith(String(org?.body.reason).slice(0, -1))).toBe(true)
    const blocks = calls.filter((c) => c.method === 'POST' && c.path === '/admin/blocks')
    expect(blocks.map((c) => c.body)).toEqual([
      expect.objectContaining({ projectId: PROJECT, resourceType: 'projects', reason: LONG_FINDING }),
    ])
    const resolve = calls.find((c) => c.method === 'PATCH' && c.path === '/admin/threats/threat1/status')
    expect(resolve?.body).toMatchObject({ status: 'resolved' })
  })

  test('blocks an organization with its projects and accounts from one link', async ({ page }) => {
    const calls: Call[] = []
    await mockAppwriteApi(page, calls)
    const reason = 'Abuse: phishing (phishing, flagged 2026-12-14)'

    await page.goto(
      `/admin/organizations/${ORG}?action=block&projects=${PROJECT},${BLOCKED_PROJECT},spared0000000000001&users=${OWNER}&reason=${encodeURIComponent(reason)}`,
      { waitUntil: 'domcontentloaded' },
    )

    const dialog = page.getByRole('dialog', { name: 'Block all' })
    // The page's organization joins the list.
    await expect(dialog.getByRole('checkbox', { name: `Organization ${ORG}` })).toBeChecked()
    await expect(dialog.getByRole('checkbox', { name: `Project ${PROJECT}` })).toBeChecked()
    await expect(dialog.getByRole('checkbox', { name: `Project ${BLOCKED_PROJECT}` })).toBeChecked()
    await expect(dialog.getByRole('checkbox', { name: `Account ${OWNER}` })).toBeChecked()
    // What each ID is, before anything is blocked.
    await expect(dialog.getByRole('region', { name: 'Organizations' }).getByText('Personal projects')).toBeVisible()
    await expect(dialog.getByText('Secure login portal')).toBeVisible()
    await expect(dialog.getByText('Mallory Phisher')).toBeVisible()
    // Spare one project.
    await dialog.getByRole('checkbox', { name: 'Project spared0000000000001' }).click()
    await dialog.getByRole('button', { name: 'Block 4' }).click()

    // A project blocked already counts as blocked.
    await expect(page.getByText('Blocked 1 organization, 2 projects and 1 account')).toBeVisible()
    const steps = calls.filter(
      (c) =>
        (c.method === 'POST' && c.path === '/admin/blocks') ||
        (c.method === 'PATCH' && c.path.startsWith('/manager/')),
    )
    expect(steps.map((c) => [c.path, c.body])).toEqual([
      ['/admin/blocks', expect.objectContaining({ projectId: PROJECT, resourceType: 'projects', reason })],
      ['/admin/blocks', expect.objectContaining({ projectId: BLOCKED_PROJECT, resourceType: 'projects', reason })],
      ['/manager/organizations/status', expect.objectContaining({ teamId: ORG, status: false, reason })],
      ['/manager/users/status', expect.objectContaining({ userId: OWNER, status: false, reason })],
    ])
  })

  test('blocks several organizations, projects and accounts from one link and retries what failed', async ({ page }) => {
    const calls: Call[] = []
    await mockAppwriteApi(page, calls)
    const reason = 'Abuse: spam-seo (seo-farm, flagged 2026-12-14)'

    await page.goto(
      `/admin/blocks?action=block&organizations=${SEO_ORG},${FLAKY_ORG},${PAID_ORG}&projects=${SEO_PROJECT},${FLAKY_PROJECT}&users=${SEO_OWNER},${FLAKY_OWNER},${BLOCKED_OWNER}&reason=${encodeURIComponent(reason)}`,
      { waitUntil: 'domcontentloaded' },
    )

    const dialog = page.getByRole('dialog', { name: 'Block all' })
    // Each row says what the ID is.
    const organizations = dialog.getByRole('region', { name: 'Organizations' })
    await expect(organizations.getByText('Menuiserie Lyon')).toBeVisible()
    const projects = dialog.getByRole('region', { name: 'Projects' })
    await expect(projects.getByText('menuiserie-lyon-porte-de-garage')).toBeVisible()
    await expect(projects.getByText('FRA', { exact: false }).first()).toBeVisible()
    const accounts = dialog.getByRole('region', { name: 'Accounts' })
    await expect(accounts.getByText('presence@menuiserie-a-lyon.fr', { exact: false })).toBeVisible()
    // A paying organization is called out; spare it.
    await expect(dialog.getByText('Atelier Meubles Bois pays for Pro')).toBeVisible()
    await dialog.getByRole('checkbox', { name: `Organization ${PAID_ORG}` }).click()
    // What is blocked already is skipped.
    await expect(dialog.getByRole('checkbox', { name: `Project ${FLAKY_PROJECT}` })).toBeDisabled()
    await expect(dialog.getByRole('checkbox', { name: `Account ${BLOCKED_OWNER}` })).toBeDisabled()
    await dialog.getByRole('button', { name: 'Block 5' }).click()

    // One organization failed; everything else went through.
    await expect(page.getByText('1 step of 5 failed. The rest are blocked; confirm again to retry.')).toBeVisible()
    await expect(dialog.getByText('The server is busy. Try again.')).toBeVisible()
    await expect(dialog.getByRole('checkbox', { name: `Account ${FLAKY_OWNER}` })).toBeDisabled()
    await dialog.getByRole('button', { name: 'Retry' }).click()

    await expect(page.getByText('Blocked 2 organizations, 1 project and 2 accounts')).toBeVisible()
    await expect(dialog).toBeHidden()
    const steps = calls.filter(
      (c) =>
        (c.method === 'POST' && c.path === '/admin/blocks') ||
        (c.method === 'PATCH' && c.path.startsWith('/manager/')),
    )
    // Projects, then organizations, then accounts; the retry runs only the failed step.
    expect(steps.map((c) => [c.path, c.body.projectId ?? c.body.teamId ?? c.body.userId])).toEqual([
      ['/admin/blocks', SEO_PROJECT],
      ['/manager/organizations/status', SEO_ORG],
      ['/manager/organizations/status', FLAKY_ORG],
      ['/manager/users/status', SEO_OWNER],
      ['/manager/users/status', FLAKY_OWNER],
      ['/manager/organizations/status', FLAKY_ORG],
    ])
    expect(steps.every((c) => c.body.reason === reason)).toBe(true)
  })

  test('searches what detections found', async ({ page }) => {
    const calls: Call[] = []
    await mockAppwriteApi(page, calls)

    await page.goto('/admin/threats', { waitUntil: 'domcontentloaded' })
    await page.getByPlaceholder('Search findings').fill('bank')

    await expect(page).toHaveURL(/q=bank/)
    await expect
      .poll(() =>
        calls.some(
          (c) =>
            c.path === '/admin/threats' &&
            c.query.includes('"method":"or"') &&
            c.query.includes('{"method":"contains","attribute":"description","values":["bank"]}') &&
            c.query.includes('{"method":"contains","attribute":"scanDomain","values":["bank"]}'),
        ),
      )
      .toBe(true)
  })

  test('charts the threats that came in, whatever their status', async ({ page }) => {
    const calls: Call[] = []
    await mockAppwriteApi(page, calls)
    const reported = [hoursAgo(0), hoursAgo(5), hoursAgo(24 * 3), hoursAgo(24 * 3), hoursAgo(24 * 20)]
    const isCount = (query: string) => query.includes('{"method":"greaterThanEqual","attribute":"$createdAt"')
    await page.route(
      (url) => url.pathname.endsWith('/admin/threats') && isCount(decodeURIComponent(url.search)),
      async (route) => {
        if (route.request().method() === 'OPTIONS') return route.fallback()
        const url = new URL(route.request().url())
        calls.push({ method: 'GET', path: '/admin/threats', query: decodeURIComponent(url.search), body: {}, project: '', impersonate: '' })
        await route.fulfill({
          status: 200,
          headers: { ...corsHeaders(route), 'content-type': 'application/json' },
          body: JSON.stringify({
            total: 0,
            threats: reported.map(($createdAt, index) => ({ ...threat(`counted${index}`, 'site'), $createdAt })),
          }),
        })
      },
    )

    await page.goto('/admin/threats?detection=scan', { waitUntil: 'domcontentloaded' })

    await expect(page.getByRole('heading', { name: 'Threats per day' })).toBeVisible()
    await expect(page.getByText('5 in 30 days')).toBeVisible()
    await expect(page.getByRole('heading', { name: 'Threats per hour' })).toBeVisible()
    await expect(page.getByText('2 in 24 hours')).toBeVisible()

    // The list shows open threats; the charts count them all, and follow the
    // other filters.
    const list = calls.find((c) => c.path === '/admin/threats' && !isCount(c.query))
    expect(list?.query).toContain('{"method":"equal","attribute":"status","values":["open"]}')
    const counts = calls.find((c) => c.path === '/admin/threats' && isCount(c.query))
    expect(counts?.query).toContain('{"method":"equal","attribute":"type","values":["scan"]}')
    expect(counts?.query).not.toContain('"status"')
  })

  test('picks threats with the Console bulk bar', async ({ page }) => {
    const calls: Call[] = []
    await mockAppwriteApi(page, calls)

    await page.goto('/admin/threats', { waitUntil: 'domcontentloaded' })
    await page.getByRole('row', { name: /bank-login/ }).getByRole('checkbox').click()

    const bar = page.getByRole('toolbar', { name: 'Bulk actions' })
    await expect(bar.getByText('1 threat selected')).toBeVisible()
    // The pagination stays under the list while rows are picked.
    await expect(page.getByRole('button', { name: 'Rows per page' })).toBeVisible()
    await bar.getByRole('button', { name: 'Cancel' }).click()
    await expect(bar).toBeHidden()
  })

  test('shows the plan of a paying organization and warns before blocking it', async ({ page }) => {
    const calls: Call[] = []
    await mockAppwriteApi(page, calls, { plan: 'tier-1' })

    await page.goto('/admin/threats', { waitUntil: 'domcontentloaded' })
    const row = page.getByRole('row', { name: /bank-login/ })
    await expect(row.getByText('Pro', { exact: true })).toBeVisible()

    await row.getByRole('button', { name: 'Block and resolve' }).click()
    const dialog = page.getByRole('dialog', { name: 'Block and resolve' })
    await expect(dialog.getByText('Personal projects pays for Pro')).toBeVisible()
    await expect(dialog.getByText(/Blocking stops a paying customer/)).toBeVisible()
  })

  test('decides on a threat from its panel and moves to the next', async ({ page }) => {
    const calls: Call[] = []
    await mockAppwriteApi(page, calls)

    await page.goto('/admin/threats?threatId=threat1', { waitUntil: 'domcontentloaded' })
    const decision = page.getByRole('group', { name: 'Decision' })
    await expect(decision.getByRole('button')).toHaveText([/Resolve/, /Dismiss/, /Block/])
    await decision.getByRole('button', { name: 'Resolve' }).click()

    await expect(page).toHaveURL(/threatId=threat2/)
    const resolve = calls.find((c) => c.method === 'PATCH' && c.path === '/admin/threats/threat1/status')
    expect(resolve?.body).toMatchObject({ status: 'resolved' })
  })

  test('opens the same menu from a right-click as from the row button', async ({ page }) => {
    const calls: Call[] = []
    await mockAppwriteApi(page, calls)

    await page.goto('/admin/threats', { waitUntil: 'domcontentloaded' })

    const row = page.getByRole('row', { name: /wallet-login/ })
    await row.getByRole('button', { name: 'threat actions' }).click()
    const button = await page.getByRole('menuitem').allTextContents()
    await page.keyboard.press('Escape')
    await row.getByRole('cell').nth(1).click({ button: 'right' })
    await expect(page.getByRole('menuitem', { name: 'Delete' })).toBeVisible()
    expect(await page.getByRole('menuitem').allTextContents()).toEqual(button)
  })

  test('opens the user picker from Impersonate in the header', async ({ page }) => {
    const calls: Call[] = []
    await mockAppwriteApi(page, calls)

    await page.goto('/admin', { waitUntil: 'domcontentloaded' })
    await page.getByRole('button', { name: 'Impersonate', exact: true }).click()

    await expect(page.getByRole('dialog', { name: 'Impersonate user' })).toBeVisible()
  })

  test('links to the dashboard from the account menu', async ({ page }) => {
    const calls: Call[] = []
    await mockAppwriteApi(page, calls)

    await page.goto('/admin/staff', { waitUntil: 'domcontentloaded' })
    await page.locator('[data-analytics="user-menu"]').click()

    const menu = page.getByRole('menu')
    await expect(menu.getByRole('menuitem', { name: 'Dashboard' })).toBeVisible()
    await expect(
      menu.getByRole('menuitem', { name: /^(Cache|Blocks|Explorer|Generator)$/ }),
    ).toHaveCount(0)
    await menu.getByRole('menuitem', { name: 'Dashboard' }).click()
    await expect(page).toHaveURL(/\/admin$/)
  })

  test('shows a 404 to an account that is not staff', async ({ page }) => {
    const calls: Call[] = []
    await mockAppwriteApi(page, calls, { staff: false })

    await page.goto('/admin/threats', { waitUntil: 'domcontentloaded' })

    await expect(page.getByRole('heading', { name: /not found/i })).toBeVisible()
    await expect(page.getByText('Operations')).toHaveCount(0)
    expect(calls.some((c) => c.path.startsWith('/admin/'))).toBe(false)
  })
})

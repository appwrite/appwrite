import { afterAll, afterEach, describe, expect, mock, test } from 'bun:test'
import { GlobalRegistrator } from '@happy-dom/global-registrator'
import { Query } from '@appwrite.io/console'
import { QueryClient, QueryClientProvider } from '@tanstack/react-query'
import { createElement, type ReactNode } from 'react'
import { join } from 'node:path'

GlobalRegistrator.register()
const { cleanup, fireEvent, render, waitFor } =
  await import('@testing-library/react')

const consoleRoot = join(import.meta.dir, '../..')
const functionsPath = join(
  consoleRoot,
  'src/components/pages/projects/$projectId/functions',
)

const realRouter = { ...(await import('@tanstack/react-router')) }
mock.module('@tanstack/react-router', () => ({
  ...realRouter,
  Link: ({ to, children }: { to: string; children?: ReactNode }) =>
    createElement('a', { href: to }, children),
  useNavigate: () => () => {},
  useParams: () => ({ projectId: 'project1', functionId: 'function1' }),
  useLocation: (opts?: {
    select?: (location: { pathname: string }) => unknown
  }) => {
    const location = { pathname: '/project1/functions/function1/domains' }
    return opts?.select ? opts.select(location) : location
  },
}))

// On Cloud, where billing is on. Other files mock these modules too.
const profilePath = join(consoleRoot, 'src/hooks/use-console-profile.ts')
const realProfile = { ...(await import(profilePath)) }
mock.module(profilePath, () => ({
  ...realProfile,
  useConsoleProfile: () => ({ isCloud: true, features: { billing: true } }),
}))
const profilesPath = join(consoleRoot, 'src/lib/console-profiles.ts')
const realProfiles = { ...(await import(profilesPath)) }
mock.module(profilesPath, () => ({
  ...realProfiles,
  isCloudProfile: () => true,
  getActiveProfileFeatures: () => ({
    ...realProfiles.getActiveProfileFeatures(),
    billing: true,
  }),
}))

const updates: Record<string, unknown>[] = []
const sdkPath = join(consoleRoot, 'src/lib/appwrite/sdk.ts')
const realSdk = { ...(await import(sdkPath)) }
mock.module(sdkPath, () => ({
  ...realSdk,
  sdk: {
    ...realSdk.sdk,
    // DomainInput asks whether the suggested domain is free.
    forConsole: {
      ...realSdk.sdk.forConsole,
      console: { getResource: async () => ({}) },
    },
    forProject: () => ({
      functions: {
        update: async (params: Record<string, unknown>) => {
          updates.push(params)
          return { $id: 'function1', name: 'Mailer', ...params }
        },
      },
    }),
  },
}))

const hooksPath = join(consoleRoot, 'src/lib/react-query/hooks/index.ts')
const realHooks = { ...(await import(hooksPath)) }
let wizardPlan: object | undefined
mock.module(hooksPath, () => ({
  ...realHooks,
  useProject: () => ({ project: { teamId: 'org1', region: 'fra' } }),
  useProjectFunction: () => ({ data: { name: 'Mailer', emailEnabled: true } }),
  useOrganizationPlan: () => ({ plan: wizardPlan }),
}))

const apexLimitPath = join(
  consoleRoot,
  'src/components/pages/projects/$projectId/shared/NewApexPlanLimit.tsx',
)
const realApexLimit = { ...(await import(apexLimitPath)) }
mock.module(apexLimitPath, () => ({
  ...realApexLimit,
  useNewApexPlanLimit: () => ({ blocked: false, limit: 0 }),
}))

// Other files leave their own mock of this module behind, without an email zone.
const consoleVariablesPath = join(
  consoleRoot,
  'src/lib/react-query/hooks/console-variables.ts',
)
const realConsoleVariables = { ...(await import(consoleVariablesPath)) }
mock.module(consoleVariablesPath, () => ({
  ...realConsoleVariables,
  useConsoleVariables: () => ({ emailDomain: 'appwrite.email' }),
}))

const { FunctionEmailCard } = await import(
  join(functionsPath, 'settings/FunctionEmailCard.tsx')
)
const { DomainTypeCard } = await import(
  join(functionsPath, 'domains/DomainTypeCard.tsx')
)
const { AddSmtpDomainWizard } = await import(
  join(functionsPath, 'domains/AddSmtpDomainWizard.tsx')
)
const { AddDomainWizard } = await import(
  join(functionsPath, 'domains/AddDomainWizard.tsx')
)

const PROMPT = /Email triggers are available on Pro and higher plans\./
const NOT_DELIVERED = /Mail to this function is not delivered/

afterEach(() => {
  cleanup()
  updates.length = 0
  wizardPlan = undefined
})

afterAll(async () => {
  // mock.restore leaves module mocks in place
  mock.module('@tanstack/react-router', () => realRouter)
  mock.module(profilePath, () => realProfile)
  mock.module(profilesPath, () => realProfiles)
  mock.module(sdkPath, () => realSdk)
  mock.module(hooksPath, () => realHooks)
  mock.module(apexLimitPath, () => realApexLimit)
  mock.module(consoleVariablesPath, () => realConsoleVariables)
  await GlobalRegistrator.unregister()
})

function renderWithData(node: ReactNode) {
  const queryClient = new QueryClient({
    defaultOptions: { queries: { staleTime: Infinity, retry: false } },
  })
  queryClient.setQueryData(
    realHooks.functionDomainsQueryOptions(
      'project1',
      'function1',
      0,
      25,
      undefined,
      [Query.equal('protocol', ['smtp'])],
    ).queryKey,
    { rules: [], total: 0 },
  )
  return render(
    createElement(QueryClientProvider, { client: queryClient }, node),
  )
}

function renderCard(plan: object | undefined, emailEnabled: boolean) {
  const view = renderWithData(
    createElement(FunctionEmailCard, {
      projectId: 'project1',
      functionId: 'function1',
      region: 'fra',
      func: { $id: 'function1', name: 'Mailer', emailEnabled },
      plan,
      orgId: 'org1',
    }),
  )
  const toggle = view.getByRole('switch') as HTMLButtonElement
  return { view, toggle }
}

describe('FunctionEmailCard by plan', () => {
  test('a plan without email triggers cannot turn the trigger on', () => {
    const { view, toggle } = renderCard({ functionsAllowEmail: false }, false)

    expect(toggle.disabled).toBe(true)
    expect(view.getByText(PROMPT)).toBeTruthy()
    expect(view.getByText('Upgrade your plan').getAttribute('href')).toBe(
      '/upgrade',
    )
  })

  test('a trigger left on after a downgrade says mail is not delivered and can be turned off', async () => {
    const { view, toggle } = renderCard({ functionsAllowEmail: false }, true)

    expect(view.getByText(NOT_DELIVERED)).toBeTruthy()
    expect(
      view.queryByText('Inbound mail for this function is accepted.'),
    ).toBeNull()
    // No address is offered: the API refuses the rule on this plan.
    expect(view.queryByPlaceholderText('my-function')).toBeNull()

    expect(toggle.disabled).toBe(false)
    fireEvent.click(toggle)
    fireEvent.click(view.getByRole('button', { name: 'Update' }))

    await waitFor(() => expect(updates).toHaveLength(1))
    expect(updates[0].emailEnabled).toBe(false)
  })

  test.each([
    ['allows email triggers', { functionsAllowEmail: true }],
    ['predates the flag', { $id: 'tier-0' }],
  ])('a plan that %s can turn the trigger on', (_name, plan) => {
    const { view, toggle } = renderCard(plan, false)

    expect(view.queryByText(PROMPT)).toBeNull()
    expect(toggle.disabled).toBe(false)
    fireEvent.click(toggle)
    expect(view.getByPlaceholderText('my-function')).toBeTruthy()
  })

  test('shows no prompt while the plan loads', () => {
    const { view, toggle } = renderCard(undefined, false)

    expect(toggle.disabled).toBe(true)
    expect(view.queryByText(PROMPT)).toBeNull()
  })

  test('does not claim mail is lost when the plan could not be read', () => {
    const { view, toggle } = renderCard({ $id: 'self-hosted' }, true)

    expect(view.queryByText(NOT_DELIVERED)).toBeNull()
    expect(toggle.disabled).toBe(false)
  })
})

describe('DomainTypeCard by plan', () => {
  const emailOption = (view: ReturnType<typeof render>) =>
    view.getByText('Email').closest('button') as HTMLButtonElement

  test('offers the upgrade instead of the settings link when locked', () => {
    const view = render(
      createElement(DomainTypeCard, {
        value: 'http',
        onChange: () => {},
        emailEnabled: false,
        emailAllowed: false,
        emailLocked: true,
        orgId: 'org1',
      }),
    )

    expect(emailOption(view).disabled).toBe(true)
    expect(view.getByText(PROMPT)).toBeTruthy()
    expect(view.queryByText('Enable it in settings')).toBeNull()
  })

  test.each([
    ['AddDomainWizard', AddDomainWizard],
    ['AddSmtpDomainWizard', AddSmtpDomainWizard],
  ])('%s locks the email option on a plan without it', (_name, Wizard) => {
    wizardPlan = { functionsAllowEmail: false }
    const view = renderWithData(createElement(Wizard))

    expect(emailOption(view).disabled).toBe(true)
    expect(view.getByText(PROMPT)).toBeTruthy()
    const add = view.getByRole('button', { name: 'Add' }) as HTMLButtonElement
    expect(add.disabled).toBe(true)
  })

  test.each([
    ['AddDomainWizard', AddDomainWizard],
    ['AddSmtpDomainWizard', AddSmtpDomainWizard],
  ])('%s keeps the email option on a plan with it', (_name, Wizard) => {
    wizardPlan = { functionsAllowEmail: true }
    const view = renderWithData(createElement(Wizard))

    expect(emailOption(view).disabled).toBe(false)
    expect(view.queryByText(PROMPT)).toBeNull()
  })

  test('AddSmtpDomainWizard can add the suggested address on a plan with it', async () => {
    wizardPlan = { functionsAllowEmail: true }
    const view = renderWithData(createElement(AddSmtpDomainWizard))

    const input = view.getByPlaceholderText('my-function') as HTMLInputElement
    await waitFor(() => expect(input.value).toStartWith('mailer-'))
    expect(input.disabled).toBe(false)
    const add = view.getByRole('button', { name: 'Add' }) as HTMLButtonElement
    await waitFor(() => expect(add.disabled).toBe(false))
  })
})

import {
  afterAll,
  afterEach,
  describe,
  expect,
  mock,
  spyOn,
  test,
} from 'bun:test'
import { GlobalRegistrator } from '@happy-dom/global-registrator'
import { QueryClient, QueryClientProvider } from '@tanstack/react-query'
import { createElement } from 'react'
import { join } from 'node:path'

GlobalRegistrator.register()
const { cleanup, fireEvent, render, waitFor } = await import(
  '@testing-library/react'
)

const consoleRoot = join(import.meta.dir, '../..')

// The curtain links to the upgrade flow through the router, which this test
// does not mount: it stands in with its title.
const curtainPath = join(consoleRoot, 'src/components/ui/upgrade-curtain.tsx')
const realCurtain = { ...(await import(curtainPath)) }
mock.module(curtainPath, () => ({
  ...realCurtain,
  UpgradeCurtain: ({ title }: { title: string }) =>
    createElement('p', null, title),
}))

// On Cloud, where billing is on. Other files mock this hook too.
const profilePath = join(consoleRoot, 'src/hooks/use-console-profile.ts')
const realProfile = { ...(await import(profilePath)) }
mock.module(profilePath, () => ({
  ...realProfile,
  useConsoleProfile: () => ({ isCloud: true, features: { billing: true } }),
}))

const sdkPath = join(consoleRoot, 'src/lib/appwrite/sdk.ts')
const { sdk } = await import(sdkPath)
const { organizationPlanQueryOptions } = await import('@/lib/react-query/hooks')
const { AIPlanGate, isPlanLookupFailure } = await import(
  '@/components/pages/projects/$projectId/shared/AIPlanGate'
)

afterEach(() => {
  cleanup()
  mock.restore()
})

afterAll(async () => {
  mock.module(curtainPath, () => realCurtain)
  mock.module(profilePath, () => realProfile)
  await GlobalRegistrator.unregister()
})

function renderGate(queryClient: QueryClient) {
  return render(
    createElement(
      QueryClientProvider,
      { client: queryClient },
      createElement(AIPlanGate, {
        organizationId: 'org',
        children: createElement('p', null, 'preview'),
      }),
    ),
  )
}

describe('isPlanLookupFailure', () => {
  test('a plan that was read is not a failure, with or without AI', () => {
    expect(isPlanLookupFailure({ $id: 'tier-0' }, null, true)).toBe(false)
    expect(isPlanLookupFailure({ $id: 'tier-1' }, null, true)).toBe(false)
  })

  test('a failed request is a failure', () => {
    expect(isPlanLookupFailure(undefined, new Error('down'), true)).toBe(true)
  })

  test('with billing on, the self-hosted stand-in is a failure', () => {
    expect(isPlanLookupFailure({ $id: 'self-hosted' }, null, true)).toBe(true)
  })

  test('without billing, the self-hosted plan is the real one', () => {
    expect(isPlanLookupFailure({ $id: 'self-hosted' }, null, false)).toBe(false)
  })
})

describe('AIPlanGate', () => {
  test('shows the upgrade curtain for a plan without AI', () => {
    const queryClient = new QueryClient()
    queryClient.setQueryData(organizationPlanQueryOptions('org').queryKey, {
      $id: 'tier-0',
      supportsAI: false,
    } as never)
    const view = renderGate(queryClient)

    expect(view.getByText('AI is not part of your plan')).toBeTruthy()
    expect(view.queryByText('Failed to load your plan')).toBeNull()
  })

  test('a plan that could not be read shows the error and reads it again', async () => {
    const queryClient = new QueryClient()
    // What the plan query keeps after a failed request on Cloud.
    queryClient.setQueryData(organizationPlanQueryOptions('org').queryKey, {
      $id: 'self-hosted',
    } as never)
    const view = renderGate(queryClient)

    expect(view.getByText('Failed to load your plan')).toBeTruthy()
    expect(view.queryByText('AI is not part of your plan')).toBeNull()

    const call = spyOn(sdk.forConsole.client, 'call').mockResolvedValue({
      $id: 'tier-0',
      supportsAI: false,
    })
    fireEvent.click(view.getByRole('button', { name: 'Try again' }))

    await waitFor(() =>
      expect(view.getByText('AI is not part of your plan')).toBeTruthy(),
    )
    expect(call).toHaveBeenCalledTimes(1)
  })
})

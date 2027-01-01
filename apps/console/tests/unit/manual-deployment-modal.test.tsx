import {
  afterAll,
  afterEach,
  beforeEach,
  describe,
  expect,
  mock,
  test,
} from 'bun:test'
import { GlobalRegistrator } from '@happy-dom/global-registrator'
import { QueryClient, QueryClientProvider } from '@tanstack/react-query'
import { createElement, type ReactNode } from 'react'
import { join } from 'node:path'

const consoleRoot = join(import.meta.dir, '../..')
const sharedDir = join(
  consoleRoot,
  'src/components/pages/projects/$projectId/shared',
)

GlobalRegistrator.register()
const { cleanup, fireEvent, render, waitFor } =
  await import('@testing-library/react')

mock.module('@stripe/stripe-js', () => ({ loadStripe: async () => null }))

const toasts: string[] = []
mock.module('sonner', () => ({
  toast: {
    success: (message: string) => toasts.push(message),
    error: (message: string) => toasts.push(message),
  },
}))

type DeploymentCall = {
  kind: 'function' | 'site'
  args: Record<string, unknown>
}
let calls: DeploymentCall[] = []

mock.module(join(consoleRoot, 'src/lib/appwrite/sdk.ts'), () => ({
  sdk: {
    forProject: () => ({
      functions: {
        createDeployment: async (args: Record<string, unknown>) => {
          calls.push({ kind: 'function', args })
          return { $id: 'deployment1' }
        },
      },
      sites: {
        createDeployment: async (args: Record<string, unknown>) => {
          calls.push({ kind: 'site', args })
          return { $id: 'deployment1' }
        },
      },
    }),
  },
}))

mock.module(join(consoleRoot, 'src/lib/i18n/translate.ts'), () => ({
  useT: () => (text: string) => text,
}))

mock.module(join(consoleRoot, 'src/lib/console-profiles.ts'), () => ({
  getActiveProfileFeatures: () => ({ billing: false }),
}))

mock.module(
  join(consoleRoot, 'src/lib/react-query/hooks/console-variables.ts'),
  () => ({
    useConsoleVariables: () => ({ computeSizeLimit: 30_000_000 }),
  }),
)

mock.module(
  join(consoleRoot, 'src/lib/react-query/hooks/organizations.ts'),
  () => ({
    useOrganizationPlan: () => ({ plan: undefined }),
  }),
)

mock.module(join(consoleRoot, 'src/lib/react-query/hooks/projects.ts'), () => ({
  projectQueryOptions: (projectId: string) => ({
    queryKey: ['project', projectId],
    queryFn: async () => ({
      $id: projectId,
      region: 'fra',
      teamId: 'team1',
    }),
  }),
}))

// Radix mounts a dialog's portal only if a DOM existed when it first loaded,
// so render the dialog in place. The real module is copied to put it back after.
const dialogPath = join(consoleRoot, 'src/components/ui/dialog.tsx')
const realDialog = { ...(await import(dialogPath)) }
const part = ({ children }: { children?: ReactNode }) =>
  createElement('div', null, children)
mock.module(dialogPath, () => ({
  ...realDialog,
  Dialog: ({ open, children }: { open?: boolean; children?: ReactNode }) =>
    open ? createElement('div', null, children) : null,
  DialogContent: part,
  DialogHeader: part,
  DialogTitle: part,
  DialogDescription: part,
}))

const { CreateManualDeploymentModal } = await import(
  join(sharedDir, 'CreateManualDeploymentModal.tsx')
)

function renderModal(
  props: Partial<{
    resourceType: 'function' | 'site'
    onSuccess: () => void
  }> = {},
) {
  const client = new QueryClient({
    defaultOptions: { queries: { retry: false } },
  })
  return render(
    createElement(
      QueryClientProvider,
      { client },
      createElement(CreateManualDeploymentModal, {
        open: true,
        onOpenChange: () => {},
        resourceType: 'function',
        projectId: 'project1',
        resourceId: 'resource1',
        maxFileSizeBytes: 30_000_000,
        ...props,
      }),
    ),
  )
}

function selectArchive(container: HTMLElement) {
  const input = container.querySelector(
    'input[type="file"]',
  ) as HTMLInputElement
  const file = new File(['code'], 'code.tar.gz', {
    type: 'application/gzip',
  })
  fireEvent.change(input, { target: { files: [file] } })
}

beforeEach(() => {
  calls = []
  toasts.length = 0
})

afterEach(() => cleanup())

afterAll(async () => {
  mock.module(dialogPath, () => realDialog)
  mock.restore()
  await GlobalRegistrator.unregister()
})

describe('CreateManualDeploymentModal', () => {
  test('activates the deployment after build by default', async () => {
    const view = renderModal()
    const checkbox = view.getByRole('checkbox')
    expect(checkbox.getAttribute('aria-checked')).toBe('true')

    selectArchive(view.container)
    fireEvent.click(view.getByRole('button', { name: 'Create deployment' }))

    await waitFor(() => expect(calls).toHaveLength(1))
    expect(calls[0].kind).toBe('function')
    expect(calls[0].args.activate).toBe(true)
    expect(toasts).toEqual([
      'Deployment is in progress. It will be automatically activated after build step completes.',
    ])
  })

  test('can create a deployment without activating it', async () => {
    const view = renderModal()
    const checkbox = view.getByRole('checkbox')
    fireEvent.click(checkbox)
    expect(checkbox.getAttribute('aria-checked')).toBe('false')

    selectArchive(view.container)
    fireEvent.click(view.getByRole('button', { name: 'Create deployment' }))

    await waitFor(() => expect(calls).toHaveLength(1))
    expect(calls[0].args.activate).toBe(false)
    expect(toasts).toEqual([
      'Deployment is in progress. You can activate it after build step completes.',
    ])
  })

  test('passes activate to site deployments too', async () => {
    const view = renderModal({ resourceType: 'site' })
    fireEvent.click(view.getByRole('checkbox'))
    expect(view.getByRole('checkbox').getAttribute('aria-checked')).toBe(
      'false',
    )

    selectArchive(view.container)
    fireEvent.click(view.getByRole('button', { name: 'Create deployment' }))

    await waitFor(() => expect(calls).toHaveLength(1))
    expect(calls[0].kind).toBe('site')
    expect(calls[0].args.activate).toBe(false)
  })
})

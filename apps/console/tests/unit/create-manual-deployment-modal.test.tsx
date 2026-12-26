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
import { createElement, type ReactNode } from 'react'
import { join } from 'node:path'
// Loaded before the DOM exists, so it does not sync its clock with the server
import { sdk } from '../../src/lib/appwrite/sdk.ts'

GlobalRegistrator.register()
const { cleanup, fireEvent, render, waitFor } = await import(
  '@testing-library/react'
)

const consoleRoot = join(import.meta.dir, '../..')

// The hooks pull in billing; loading Stripe would inject its script into the DOM
mock.module('@stripe/stripe-js', () => ({ loadStripe: async () => null }))

// Radix mounts a dialog's portal only if a DOM existed when it first loaded,
// which depends on the files run before this one, so the dialog renders in
// place. The real module is copied to put it back afterwards.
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
  join(
    consoleRoot,
    'src/components/pages/projects/$projectId/shared/CreateManualDeploymentModal.tsx',
  )
)

afterEach(() => {
  cleanup()
  mock.restore()
})

afterAll(async () => {
  mock.module(dialogPath, () => realDialog)
  mock.restore()
  await GlobalRegistrator.unregister()
})

function deploy(resourceType: 'function' | 'site', uncheck: boolean) {
  const createDeployment = mock(async (_params: { activate: boolean }) => ({
    $id: 'deployment1',
  }))
  spyOn(sdk, 'forProject').mockReturnValue({
    functions: { createDeployment },
    sites: { createDeployment },
  } as unknown as ReturnType<typeof sdk.forProject>)

  const view = render(
    createElement(
      QueryClientProvider,
      { client: new QueryClient() },
      createElement(CreateManualDeploymentModal, {
        open: true,
        onOpenChange: () => {},
        resourceType,
        projectId: 'project1',
        resourceId: 'resource1',
        maxFileSizeBytes: 30_000_000,
      }),
    ),
  )

  const input = view.container.querySelector(
    'input[type="file"]',
  ) as HTMLInputElement
  const file = new File(['archive'], 'code.tar.gz', {
    type: 'application/gzip',
  })
  fireEvent.change(input, { target: { files: [file] } })

  const checkbox = view.getByRole('checkbox', {
    name: 'Activate deployment after build',
  })
  expect(checkbox.getAttribute('aria-checked')).toBe('true')
  if (uncheck) fireEvent.click(checkbox)

  fireEvent.click(view.getByRole('button', { name: 'Create deployment' }))
  return createDeployment
}

describe('CreateManualDeploymentModal', () => {
  for (const resourceType of ['function', 'site'] as const) {
    test(`activates the ${resourceType} deployment after build by default`, async () => {
      const createDeployment = deploy(resourceType, false)

      await waitFor(() => expect(createDeployment).toHaveBeenCalledTimes(1))
      expect(createDeployment.mock.calls[0][0]).toMatchObject({
        activate: true,
      })
    })

    test(`leaves the ${resourceType} deployment inactive when unchecked`, async () => {
      const createDeployment = deploy(resourceType, true)

      await waitFor(() => expect(createDeployment).toHaveBeenCalledTimes(1))
      expect(createDeployment.mock.calls[0][0]).toMatchObject({
        activate: false,
      })
    })
  }
})

import { afterAll, afterEach, describe, expect, mock, test } from 'bun:test'
import { registerDom, unregisterDom } from './dom.ts'
import type { Models } from '@appwrite.io/console'
import { QueryClient, QueryClientProvider } from '@tanstack/react-query'
import * as actualRouter from '@tanstack/react-router'
import { createElement, type ReactNode } from 'react'
import { join } from 'node:path'

registerDom()
const { cleanup, render } = await import('@testing-library/react')

const realRouter = { ...actualRouter }

mock.module('@tanstack/react-router', () => ({
  ...realRouter,
  useNavigate: () => () => Promise.resolve(),
}))

const consoleRoot = join(import.meta.dir, '../..')

// Radix mounts a dialog's portal only if a DOM existed when it first loaded, so render it in place.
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
const { CreateBuild } = await import(
  join(
    consoleRoot,
    'src/components/pages/projects/$projectId/distribution/$appId/builds/_components/CreateBuild.tsx',
  )
)

const app = {
  $id: 'app',
  name: 'Acme Shop',
  providerBranch: 'main',
} as Models.DistributionApp

const target = {
  $id: 'ios',
  name: 'App Store',
  platform: 'ios',
  versionStrategy: 'auto',
} as unknown as Models.DistributionTarget

const queryClient = new QueryClient()

function dialog(open: boolean, targets: Models.DistributionTarget[]) {
  return createElement(
    QueryClientProvider,
    { client: queryClient },
    createElement(CreateBuild, {
      open,
      onOpenChange: () => {},
      projectId: 'project',
      app,
      targets,
    }),
  )
}

function createButton(view: ReturnType<typeof render>) {
  return view.getByRole('button', { name: 'Create' }) as HTMLButtonElement
}

afterEach(() => {
  cleanup()
})

afterAll(async () => {
  mock.restore()
  mock.module('@tanstack/react-router', () => realRouter)
  mock.module(dialogPath, () => realDialog)
  await unregisterDom()
})

describe('creating a distribution build', () => {
  test('opening the dialog starts from the targets loaded since it was mounted', () => {
    const view = render(dialog(false, []))
    view.rerender(dialog(false, [target]))
    view.rerender(dialog(true, [target]))

    expect(createButton(view).disabled).toBe(false)
  })

  test('targets that arrive while the dialog is open select the first one', () => {
    const view = render(dialog(true, []))
    expect(createButton(view).disabled).toBe(true)

    view.rerender(dialog(true, [target]))

    expect(createButton(view).disabled).toBe(false)
  })
})

import { afterAll, afterEach, describe, expect, mock, test } from 'bun:test'
import { registerDom, unregisterDom } from './dom.ts'
import type { Models } from '@appwrite.io/console'
import { QueryClient, QueryClientProvider } from '@tanstack/react-query'
import * as actualRouter from '@tanstack/react-router'
import { createElement } from 'react'
import { join } from 'node:path'

registerDom()
const { cleanup, render, screen } = await import('@testing-library/react')

const realRouter = { ...actualRouter }

mock.module('@tanstack/react-router', () => ({
  ...realRouter,
  useNavigate: () => () => Promise.resolve(),
}))

const consoleRoot = join(import.meta.dir, '../..')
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

function createButton() {
  return screen.getByRole('button', { name: 'Create' }) as HTMLButtonElement
}

afterEach(() => {
  cleanup()
})

afterAll(async () => {
  mock.restore()
  mock.module('@tanstack/react-router', () => realRouter)
  await unregisterDom()
})

describe('creating a distribution build', () => {
  test('opening the dialog starts from the targets loaded since it was mounted', () => {
    const view = render(dialog(false, []))
    view.rerender(dialog(false, [target]))
    view.rerender(dialog(true, [target]))

    expect(createButton().disabled).toBe(false)
  })

  test('targets that arrive while the dialog is open select the first one', () => {
    const view = render(dialog(true, []))
    expect(createButton().disabled).toBe(true)

    view.rerender(dialog(true, [target]))

    expect(createButton().disabled).toBe(false)
  })
})

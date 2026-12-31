import { afterAll, afterEach, expect, mock, spyOn, test } from 'bun:test'
import { GlobalRegistrator } from '@happy-dom/global-registrator'
import { QueryClient, QueryClientProvider } from '@tanstack/react-query'
import {
  createMemoryHistory,
  createRootRoute,
  createRouter,
  RouterProvider,
} from '@tanstack/react-router'
import { createElement } from 'react'
import { join } from 'node:path'

GlobalRegistrator.register()
const { cleanup, render } = await import('@testing-library/react')

const fetchSpy = spyOn(globalThis, 'fetch').mockImplementation((() =>
  Promise.resolve(Response.json({}))) as unknown as typeof fetch)

const consoleRoot = join(import.meta.dir, '../..')
let isCloud = false
let appwriteVersion = ''

const profilePath = join(consoleRoot, 'src/hooks/use-console-profile.ts')
const realProfile = { ...(await import(profilePath)) }
mock.module(profilePath, () => ({
  ...realProfile,
  useConsoleProfile: () => ({
    isCloud,
    features: { billing: false, systemStatus: false },
  }),
}))

const configPath = join(consoleRoot, 'src/lib/runtime-config.ts')
const realConfig = { ...(await import(configPath)) }
mock.module(configPath, () => ({
  ...realConfig,
  getRuntimeConfig: () => ({
    ...realConfig.getRuntimeConfig(),
    appwriteVersion,
  }),
}))

const { SupportPanel } = await import('@/components/global/shared/SupportPanel')

afterEach(cleanup)

afterAll(async () => {
  fetchSpy.mockRestore()
  mock.module(profilePath, () => realProfile)
  mock.module(configPath, () => realConfig)
  await GlobalRegistrator.unregister()
})

async function renderPanel() {
  const router = createRouter({
    routeTree: createRootRoute({
      component: () => createElement(SupportPanel, {}),
    }),
    history: createMemoryHistory({ initialEntries: ['/'] }),
  })
  const view = render(
    createElement(
      QueryClientProvider,
      { client: new QueryClient() },
      createElement(RouterProvider, { router: router as never }),
    ),
  )
  await view.findByText('Contact Support')
  return view
}

test('self-hosted shows the full server version, patch included', async () => {
  isCloud = false
  appwriteVersion = '2.7.5'
  const view = await renderPanel()
  expect(view.getByText('Appwrite version')).toBeTruthy()
  expect(view.getByText('2.7.5')).toBeTruthy()
})

test('self-hosted hides the row when no version is configured', async () => {
  isCloud = false
  appwriteVersion = ''
  const view = await renderPanel()
  expect(view.queryByText('Appwrite version')).toBeNull()
})

test('Cloud never shows the version', async () => {
  isCloud = true
  appwriteVersion = '2.7.5'
  const view = await renderPanel()
  expect(view.queryByText('Appwrite version')).toBeNull()
  expect(view.queryByText('2.7.5')).toBeNull()
})

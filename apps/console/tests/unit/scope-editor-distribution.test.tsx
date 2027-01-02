import { afterAll, afterEach, describe, expect, mock, test } from 'bun:test'
import { registerDom, unregisterDom } from './dom.ts'
import type { Models } from '@appwrite.io/console'
import { QueryClient, QueryClientProvider } from '@tanstack/react-query'
import * as actualRouter from '@tanstack/react-router'
import { createElement, useState } from 'react'
import { join } from 'node:path'
import * as actualConsoleProfile from '../../src/hooks/use-console-profile.ts'
import { consoleProjectScopesQueryOptions } from '../../src/lib/react-query/hooks/console-project-scopes.ts'
import * as actualConsoleVariables from '../../src/lib/react-query/hooks/console-variables.ts'

registerDom()
const { act, cleanup, fireEvent, render, waitFor } = await import(
  '@testing-library/react'
)

const consoleRoot = join(import.meta.dir, '../..')
const consoleProfilePath = join(consoleRoot, 'src/hooks/use-console-profile.ts')
const consoleVariablesPath = join(
  consoleRoot,
  'src/lib/react-query/hooks/console-variables.ts',
)
// Copy the real modules now: the namespace imports are live and point at the mocks once they are set.
const realRouter = { ...actualRouter }
const realConsoleProfile = { ...actualConsoleProfile }
const realConsoleVariables = { ...actualConsoleVariables }

let distributionEnabled = false

mock.module('@tanstack/react-router', () => ({
  ...realRouter,
  useParams: () => ({}),
}))
mock.module(consoleProfilePath, () => ({
  ...realConsoleProfile,
  useConsoleProfile: () => ({ features: { distribution: true } }),
}))
mock.module(consoleVariablesPath, () => ({
  ...realConsoleVariables,
  useConsoleVariables: () => ({ distributionEnabled }),
}))

const { ScopeEditor } = await import(
  join(consoleRoot, 'src/components/global/shared/ScopeEditor.tsx')
)

const CATALOG: Models.ConsoleKeyScopeList = {
  total: 3,
  scopes: [
    {
      $id: 'users.read',
      description: 'Read users',
      category: 'Auth',
      deprecated: false,
    },
    {
      $id: 'distribution.read',
      description: 'Read distribution apps',
      category: 'Distribution',
      deprecated: false,
    },
    {
      $id: 'distribution.write',
      description: 'Write distribution apps',
      category: 'Distribution',
      deprecated: false,
    },
  ],
}

const STORED = ['users.read', 'distribution.read', 'distribution.write']

function renderEditor(enabled: boolean) {
  distributionEnabled = enabled
  const queryClient = new QueryClient()
  queryClient.setQueryData(consoleProjectScopesQueryOptions().queryKey, CATALOG)

  const submitted: { current: string[] } = { current: STORED }
  function Harness() {
    const [scopes, setScopes] = useState<string[]>(STORED)
    return createElement(ScopeEditor, {
      value: scopes,
      onChange: (next: string[]) => {
        submitted.current = next
        setScopes(next)
      },
    })
  }
  const view = render(
    createElement(
      QueryClientProvider,
      { client: queryClient },
      createElement(Harness),
    ),
  )
  return { view, submitted }
}

afterEach(() => {
  cleanup()
})

afterAll(async () => {
  mock.restore()
  // mock.restore leaves module mocks in place
  mock.module('@tanstack/react-router', () => realRouter)
  mock.module(consoleProfilePath, () => realConsoleProfile)
  mock.module(consoleVariablesPath, () => realConsoleVariables)
  await unregisterDom()
})

describe('ScopeEditor distribution scopes', () => {
  test('lists distribution scopes while the feature is enabled', async () => {
    const { view } = renderEditor(true)

    await waitFor(() => expect(view.getByText('Auth')).toBeTruthy())
    expect(view.getByText('Distribution')).toBeTruthy()
  })

  test('hides stored distribution scopes while disabled but keeps them in the submitted value', async () => {
    const { view, submitted } = renderEditor(false)

    await waitFor(() => expect(view.getByText('Auth')).toBeTruthy())
    expect(view.queryByText('Distribution')).toBeNull()

    await act(async () => {
      fireEvent.click(view.getByRole('button', { name: 'Deselect all' }))
    })
    expect(submitted.current).toEqual([
      'distribution.read',
      'distribution.write',
    ])

    await act(async () => {
      fireEvent.click(view.getByRole('button', { name: 'Select all' }))
    })
    expect([...submitted.current].sort()).toEqual([...STORED].sort())
    expect(view.queryByText('Distribution')).toBeNull()
  })
})

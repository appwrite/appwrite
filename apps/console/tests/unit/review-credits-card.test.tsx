import { afterAll, afterEach, describe, expect, mock, test } from 'bun:test'
import { GlobalRegistrator } from '@happy-dom/global-registrator'
import * as actualRouter from '@tanstack/react-router'
import { createElement, type ReactNode } from 'react'
import { join } from 'node:path'
import * as actualConsoleProfile from '../../src/hooks/use-console-profile.ts'
import * as actualHooks from '../../src/lib/react-query/hooks/index.ts'

GlobalRegistrator.register({ url: 'http://localhost/' })
const { cleanup, render } = await import('@testing-library/react')

const consoleRoot = join(import.meta.dir, '../..')

// The hooks pull in billing; loading Stripe would inject its script into the DOM
mock.module('@stripe/stripe-js', () => ({ loadStripe: async () => null }))

let plan: Record<string, unknown> = {}
let spent = 0
let organization: Record<string, unknown> = {}
mock.module(join(consoleRoot, 'src/lib/react-query/hooks/index.ts'), () => ({
  ...actualHooks,
  useOrganizationById: () => ({ organization, isLoading: false }),
  useOrganizationPlan: () => ({ plan, isLoading: false }),
  useOrganizationUsage: () => ({
    usage: { reviewCreditsTotal: spent },
    isLoading: false,
  }),
}))
mock.module(join(consoleRoot, 'src/hooks/use-console-profile.ts'), () => ({
  ...actualConsoleProfile,
  useConsoleProfile: () => ({ isCloud: true }),
}))
mock.module('@tanstack/react-router', () => ({
  ...actualRouter,
  Link: ({ children, ...props }: { children?: ReactNode; to?: string }) =>
    createElement('a', props, children),
}))

const { Credits } = await import(
  join(
    consoleRoot,
    'src/components/pages/projects/$projectId/reviews/_components/Credits.tsx',
  )
)

const LAST_REVIEW =
  'One more normal review uses the rest of the included credits.'

function renderCard(options: {
  allowance: number
  used: number
  budgeting?: boolean
  overage?: boolean
}) {
  plan = { reviewCredits: options.allowance, budgeting: options.budgeting }
  spent = options.used
  organization = { $id: 'org1', reviewCreditsOverage: options.overage }
  return render(
    createElement(Credits, { projectId: 'p1', organizationId: 'org1' }),
  )
}

afterEach(() => {
  cleanup()
})

afterAll(() => {
  GlobalRegistrator.unregister()
})

describe('review credits card', () => {
  test('warns while one normal review is left', () => {
    const view = renderCard({ allowance: 100, used: 50 })
    expect(view.container.textContent).toContain(LAST_REVIEW)
    expect(view.container.textContent).toContain('Access is then restricted')
  })

  test('does not warn with more than one review left', () => {
    const view = renderCard({ allowance: 100, used: 40 })
    expect(view.container.textContent).not.toContain(LAST_REVIEW)
  })

  test('shows the block, not the warning, once the credits are used', () => {
    const view = renderCard({ allowance: 100, used: 100 })
    expect(view.container.textContent).not.toContain(LAST_REVIEW)
    expect(view.container.textContent).toContain(
      'All included credits are used.',
    )
  })

  test('does not warn when extra credits can be bought', () => {
    const view = renderCard({
      allowance: 2000,
      used: 1990,
      budgeting: true,
      overage: true,
    })
    expect(view.container.textContent).not.toContain(LAST_REVIEW)
  })

  test('budget plans with extra credits off are told reviews stop', () => {
    const view = renderCard({
      allowance: 2000,
      used: 1990,
      budgeting: true,
      overage: false,
    })
    expect(view.container.textContent).toContain('Reviews then stop')
  })
})

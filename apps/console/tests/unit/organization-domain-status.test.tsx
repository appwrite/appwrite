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
import * as actualRouter from '@tanstack/react-router'
import { createElement, type ReactNode } from 'react'
import { join } from 'node:path'
import type { Models } from '@appwrite.io/console'
import * as actualConsoleProfile from '../../src/hooks/use-console-profile.ts'
import * as actualHooks from '../../src/lib/react-query/hooks/index.ts'

GlobalRegistrator.register({ url: 'http://localhost/' })
const { cleanup, fireEvent, render, waitFor } = await import(
  '@testing-library/react'
)

const consoleRoot = join(import.meta.dir, '../..')
const children = ({ children }: { children?: ReactNode }) =>
  createElement('div', null, children)

// The hooks pull in billing; loading Stripe would inject its script into the DOM
mock.module('@stripe/stripe-js', () => ({ loadStripe: async () => null }))

let tab = ''
mock.module('@tanstack/react-router', () => ({
  ...actualRouter,
  Link: children,
  useNavigate: () => () => {},
  useParams: () => ({ orgId: 'org1', domainId: 'domain1' }),
  useLocation: () => ({
    pathname: `/organizations/org1/domains/domain1${tab}`,
    search: '',
    searchStr: '',
    hash: '',
  }),
  useSearch: () => ({}),
}))

mock.module(join(consoleRoot, 'src/hooks/use-console-profile.ts'), () => ({
  ...actualConsoleProfile,
  useConsoleProfile: () => ({ isCloud: true, features: {} }),
}))

mock.module(
  join(consoleRoot, 'src/components/global/layout/ConsoleLayout.tsx'),
  () => ({ ConsoleLayout: children }),
)

mock.module(
  join(
    consoleRoot,
    'src/components/pages/projects/$projectId/shared/ServiceHeader.tsx',
  ),
  () => ({
    ServiceHeader: ({
      contentAfterBorder,
    }: {
      contentAfterBorder?: ReactNode
    }) => createElement('div', null, contentAfterBorder),
  }),
)

const query = { data: undefined, isLoading: false, refetch: async () => ({}) }
mock.module(join(consoleRoot, 'src/lib/react-query/hooks/index.ts'), () => ({
  ...actualHooks,
  useDomain: () => query,
  useDomainZone: () => query,
  useDomainTransferStatus: () => query,
  useDomainRecords: () => ({ dnsRecords: [], total: 0, isLoading: false }),
  useOrganizations: () => ({ organizations: [], isLoading: false }),
}))

const { toast } = await import('sonner')
const { sdk } = await import('../../src/lib/appwrite/sdk.ts')

const { View } = await import(
  join(
    consoleRoot,
    'src/components/pages/organizations/$orgId/domains/$domainId/View.tsx',
  )
)

const { DomainPrivacyCard } = await import(
  join(
    consoleRoot,
    'src/components/pages/organizations/$orgId/domains/_components/DomainPrivacyCard.tsx',
  )
)

function renderView(
  nameservers: string,
  deadline?: string | null,
  attributes: { registrar?: string; transferStatus?: string } = {},
) {
  const domain = {
    $id: 'domain1',
    domain: 'example.com',
    nameservers,
    registrar: '',
    autoRenewal: false,
    registrantVerificationEmail: 'owner@example.com',
    registrantVerificationDeadline: deadline,
    ...attributes,
  } as unknown as Models.Domain
  return render(
    createElement(
      QueryClientProvider,
      { client: new QueryClient() },
      createElement(View, {
        initialData: { domain, records: { dnsRecords: [], total: 0 } },
      }),
    ),
  )
}

afterEach(() => {
  cleanup()
  tab = ''
})

afterAll(async () => {
  mock.restore()
  await GlobalRegistrator.unregister()
})

const { TransferDnsChoice, DnsReview } = await import(
  join(
    consoleRoot,
    'src/components/pages/organizations/$orgId/domains/_components/DnsReview.tsx',
  )
)

describe('transfer and routing review', () => {
  test('keeps external DNS as a valid completed state', () => {
    const view = renderView('', null, {
      registrar: 'appwrite',
      transferStatus: 'completed',
    })
    expect(view.getByText('Review DNS migration')).toBeTruthy()
    expect(view.queryByText('Retry Verification')).toBeNull()
  })
  test('changing DNS provider clears the previous approval', () => {
    const onChange = mock(() => {})
    const view = render(
      <QueryClientProvider client={new QueryClient()}>
        <TransferDnsChoice
          domain="example.com"
          domainId="domain1"
          onChange={onChange}
        />
      </QueryClientProvider>,
    )
    fireEvent.click(view.getByRole('checkbox'))
    expect(onChange).toHaveBeenLastCalledWith('keep')
    fireEvent.click(view.getByText('Move DNS to Appwrite'))
    expect(onChange).toHaveBeenLastCalledWith(null)
    expect(view.queryByRole('checkbox')).toBeNull()
  })
  test('only submits an approved revision and discards a stale plan', async () => {
    const call = spyOn(sdk.forConsole.domains.client, 'call')
      .mockResolvedValueOnce({
        state: 'review',
        revision: 'revision1',
        servers: [],
        observed: [],
        rows: [
          {
            change: 'remove',
            name: 'api',
            type: 'A',
            value: '192.0.2.10',
            ttl: 300,
            target: 'custom',
          },
        ],
      })
      .mockRejectedValueOnce(new Error('Review again'))
    const view = render(
      <QueryClientProvider client={new QueryClient()}>
        <DnsReview domain="api.example.com" domainId="domain1" ruleId="rule1" />
      </QueryClientProvider>,
    )
    fireEvent.click(view.getByText('Review connection'))
    await waitFor(() => expect(view.getByText('192.0.2.10')).toBeTruthy())
    const button = view.getByRole('button', {
      name: 'Apply routing',
    }) as HTMLButtonElement
    expect(button.disabled).toBe(true)
    fireEvent.click(view.getByRole('checkbox'))
    fireEvent.click(button)
    await waitFor(() =>
      expect(view.getByRole('alert').textContent).toBe('Review again'),
    )
    expect(call.mock.calls[1][3]).toEqual({
      domainId: 'domain1',
      mode: 'connect',
      ruleId: 'rule1',
      revision: 'revision1',
    })
    expect(view.queryByText('Apply routing')).toBeNull()
    call.mockRestore()
  })
})

describe('organization domain nameservers', () => {
  test('shows Appwrite nameservers without a Status', () => {
    const view = renderView('Appwrite')

    expect(view.getByText('Appwrite')).toBeTruthy()
    expect(view.queryByText('Status')).toBeNull()
    expect(view.queryByText('Verify')).toBeNull()
  })

  test('shows external nameservers, not a pending Status', () => {
    // The server sends "Appwrite" or an empty string
    const view = renderView('')

    expect(view.getAllByText('3rd party').length).toBeGreaterThan(0)
    // The banner's Retry Verification checks them; the field adds no second button
    expect(view.queryByText('Verify')).toBeNull()
    expect(view.queryByText('Status')).toBeNull()
    expect(view.queryByText('Pending')).toBeNull()
  })
})

describe('organization domain registrant verification', () => {
  const DAY = 86_400_000
  const pending = "Verify the registrant's email address"
  const overdue = 'Registrant verification overdue'

  test.each([
    ['a future deadline', new Date(Date.now() + DAY).toISOString(), pending],
    ['a past deadline', new Date(Date.now() - DAY).toISOString(), overdue],
    ['no deadline', null, null],
    ['a field the server does not send', undefined, null],
    ['a malformed deadline', 'soon', null],
  ])('%s', (_, deadline, title) => {
    const view = renderView('Appwrite', deadline)

    for (const banner of [pending, overdue]) {
      expect(view.queryByText(banner) !== null).toBe(banner === title)
    }
    expect(view.queryByText(/owner@example\.com/) !== null).toBe(title !== null)
  })

  test('sends the email again, and shows why the API refused', async () => {
    const { client } = sdk.forConsole.domains
    let answer = () => Promise.resolve({})
    const call = spyOn(client, 'call').mockImplementation(() => answer())
    const success = spyOn(toast, 'success')
    const error = spyOn(toast, 'error')
    const view = renderView(
      'Appwrite',
      new Date(Date.now() + DAY).toISOString(),
    )
    const button = view.getByRole('button', {
      name: 'Resend verification email',
    }) as HTMLButtonElement

    let finish = () => {}
    answer = () =>
      new Promise((resolve) => {
        finish = () => resolve({})
      })
    fireEvent.click(button)
    await waitFor(() => expect(button.disabled).toBe(true))
    fireEvent.click(button)
    finish()
    await waitFor(() =>
      expect(success).toHaveBeenCalledWith('Verification email sent'),
    )
    expect(call).toHaveBeenCalledTimes(1)
    const [method, url] = call.mock.calls[0]
    expect(method).toBe('post')
    expect(url.pathname).toEndWith('/domains/domain1/registrant/verification')

    answer = () => Promise.reject(new Error('Please try again in 15 minutes.'))
    await waitFor(() => expect(button.disabled).toBe(false))
    fireEvent.click(button)
    await waitFor(() =>
      expect(error).toHaveBeenCalledWith('Please try again in 15 minutes.'),
    )
  })
})

describe('organization domain WHOIS privacy', () => {
  function renderCard() {
    return render(
      createElement(
        QueryClientProvider,
        {
          client: new QueryClient({
            defaultOptions: { queries: { retry: false } },
          }),
        },
        createElement(DomainPrivacyCard, { domainId: 'domain1' }),
      ),
    )
  }

  test('turns privacy off, and keeps it when the API refuses', async () => {
    let refuse = false
    let enabled = true
    const call = spyOn(
      sdk.forConsole.domains.client,
      'call',
    ).mockImplementation(async (method, _url, _headers, payload) => {
      if (method === 'patch') {
        if (refuse) throw new Error('Not supported')
        enabled = payload?.enabled
      }
      return { enabled }
    })
    call.mockClear()
    const view = renderCard()
    const toggle = view.getByRole('switch') as HTMLButtonElement
    const update = view.getByRole('button', {
      name: 'Update',
    }) as HTMLButtonElement

    await waitFor(() => expect(view.getByText('Enabled')).toBeTruthy())
    expect(update.disabled).toBe(true)

    fireEvent.click(toggle)
    fireEvent.click(update)
    await waitFor(() => expect(enabled).toBe(false))
    await waitFor(() => expect(view.getByText('Disabled')).toBeTruthy())
    const [method, url] = call.mock.calls.at(-1)!
    expect(method).toBe('patch')
    expect(url.pathname).toEndWith('/domains/domain1/privacy')

    refuse = true
    await waitFor(() => expect(toggle.disabled).toBe(false))
    fireEvent.click(toggle)
    fireEvent.click(update)
    await waitFor(() => expect(call).toHaveBeenCalledTimes(3))
    await waitFor(() => expect(view.getByText('Disabled')).toBeTruthy())
  })

  test.each([
    ['registered with Appwrite', { registrar: 'appwrite' }, true],
    ['at another registrar', { registrar: '' }, false],
    [
      'being transferred',
      { registrar: 'appwrite', transferStatus: 'pending_registry' },
      false,
    ],
  ])('for a domain %s', (_, attributes, shown) => {
    const call = spyOn(sdk.forConsole.domains.client, 'call').mockResolvedValue(
      { enabled: true },
    )
    call.mockClear()
    tab = '/settings'
    const view = renderView('Appwrite', null, attributes)

    expect(view.getByText('Auto renewal')).toBeTruthy()
    expect(view.queryByText('WHOIS privacy') !== null).toBe(shown)
    const paths = call.mock.calls.map(([, url]) => url.pathname)
    expect(paths.some((path) => path.endsWith('/privacy'))).toBe(shown)
  })

  test('cannot be changed while the setting is unknown', async () => {
    spyOn(sdk.forConsole.domains.client, 'call').mockRejectedValue(
      new Error('Route not found'),
    )
    const view = renderCard()

    await waitFor(() =>
      expect(view.getByText(/Could not load this setting/)).toBeTruthy(),
    )
    expect((view.getByRole('switch') as HTMLButtonElement).disabled).toBe(true)
  })
})

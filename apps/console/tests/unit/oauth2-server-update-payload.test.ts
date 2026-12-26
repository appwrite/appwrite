import { describe, expect, mock, test } from 'bun:test'

// The page pulls in billing; loading Stripe would inject its script into the DOM
mock.module('@stripe/stripe-js', () => ({ loadStripe: async () => null }))

const { buildUpdatePayload } = await import(
  '../../src/components/pages/projects/$projectId/auth/oauth2-server/settings/View.tsx'
)
type OAuth2ServerFormState = Parameters<typeof buildUpdatePayload>[0]

const hours = { value: '1', unit: 'hours' } as const

function state(
  overrides: Partial<OAuth2ServerFormState> = {},
): OAuth2ServerFormState {
  return {
    enabled: true,
    authorizationUrl: 'https://example.com/consent',
    scopes: [],
    defaultScopes: [],
    authorizationDetailsTypes: [],
    accessToken: hours,
    refreshToken: hours,
    publicAccessToken: hours,
    publicRefreshToken: hours,
    confidentialPkce: false,
    verificationUrl: '',
    userCodeLength: null,
    userCodeFormat: 'alphanumeric',
    deviceCode: hours,
    installationScopes: [],
    installationAccessToken: hours,
    ...overrides,
  } as OAuth2ServerFormState
}

describe('buildUpdatePayload', () => {
  test('omits the verification URL when device flow is disabled', () => {
    // The API rejects an empty `verificationUrl`; omitting it clears the URL.
    for (const section of [
      'status',
      'integration',
      'tokens',
      'device',
      'installations',
    ] as const) {
      const payload = buildUpdatePayload(state(), state(), section)
      expect(payload).not.toHaveProperty('verificationUrl')
    }
  })

  test('omits a whitespace-only verification URL', () => {
    const form = state({ verificationUrl: '   ' })
    const payload = buildUpdatePayload(state(), form, 'device')
    expect(payload).not.toHaveProperty('verificationUrl')
  })

  test('clears a saved verification URL when device flow is turned off', () => {
    const server = state({ verificationUrl: 'https://example.com/device' })
    const payload = buildUpdatePayload(server, state(), 'device')
    expect(payload).not.toHaveProperty('verificationUrl')
  })

  test('sends the verification URL when device flow is enabled', () => {
    const server = state({ verificationUrl: ' https://example.com/device ' })
    const payload = buildUpdatePayload(server, state(), 'status')
    expect(payload.verificationUrl).toBe('https://example.com/device')
  })
})

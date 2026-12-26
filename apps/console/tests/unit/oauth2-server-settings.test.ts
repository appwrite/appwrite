import { describe, expect, it } from 'bun:test'
import type { Models } from '@appwrite.io/console'
import {
  buildUpdatePayload,
  formStateFromProject,
  type OAuth2ServerSection,
} from '@/lib/oauth2-server/settings'

const project = (overrides: Partial<Models.Project> = {}) =>
  ({
    oAuth2ServerEnabled: true,
    oAuth2ServerAuthorizationUrl: 'https://example.com/authorize',
    oAuth2ServerVerificationUrl: null,
    ...overrides,
  }) as unknown as Models.Project

const sections: OAuth2ServerSection[] = [
  'status',
  'integration',
  'tokens',
  'device',
  'installations',
]

describe('buildUpdatePayload', () => {
  it.each(sections)(
    'leaves verificationUrl out when device flow is disabled (%s)',
    (section) => {
      const state = formStateFromProject(project())

      const payload = buildUpdatePayload(state, state, section)

      expect(payload.verificationUrl).toBeUndefined()
    },
  )

  it('leaves verificationUrl out when device flow is switched off', () => {
    const server = formStateFromProject(
      project({ oAuth2ServerVerificationUrl: 'https://example.com/device' }),
    )

    const payload = buildUpdatePayload(
      server,
      { ...server, verificationUrl: '' },
      'device',
    )

    expect(payload.verificationUrl).toBeUndefined()
  })

  it('sends the trimmed verificationUrl when device flow is enabled', () => {
    const server = formStateFromProject(project())

    const payload = buildUpdatePayload(
      server,
      { ...server, verificationUrl: ' https://example.com/device ' },
      'device',
    )

    expect(payload.verificationUrl).toBe('https://example.com/device')
  })

  it('keeps the saved verificationUrl when another card is updated', () => {
    const server = formStateFromProject(
      project({ oAuth2ServerVerificationUrl: 'https://example.com/device' }),
    )

    const payload = buildUpdatePayload(server, server, 'tokens')

    expect(payload.verificationUrl).toBe('https://example.com/device')
  })
})

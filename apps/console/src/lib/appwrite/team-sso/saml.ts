/**
 * Hand-written SAML provider routes: they are new in Cloud and have not shipped
 * in a Console SDK release yet. Keep them in step with Cloud's
 * `Modules/Teams/Http/Teams/SSO/Providers/SAML`, and switch to
 * `teams.createSamlSsoProvider` and `teams.updateSamlSsoProvider` once they ship.
 */

import type { Client } from '@appwrite.io/console'

import type { SamlProviderParams, SSOProvider } from './models'

function call(
  client: Client,
  method: 'post' | 'put',
  path: string,
  params: SamlProviderParams,
): Promise<SSOProvider> {
  return client.call(
    method,
    new URL(client.config.endpoint + path),
    {
      'X-Appwrite-Project': client.config.project,
      'content-type': 'application/json',
    },
    params,
  ) as Promise<SSOProvider>
}

export function createSamlSsoProvider(
  client: Client,
  { teamId, ...params }: SamlProviderParams & { teamId: string },
): Promise<SSOProvider> {
  return call(
    client,
    'post',
    `/teams/${encodeURIComponent(teamId)}/sso/providers/saml`,
    params,
  )
}

/** Replaces the provider's settings: a field left out is cleared. */
export function updateSamlSsoProvider(
  client: Client,
  {
    teamId,
    providerId,
    ...params
  }: SamlProviderParams & { teamId: string; providerId: string },
): Promise<SSOProvider> {
  return call(
    client,
    'put',
    `/teams/${encodeURIComponent(teamId)}/sso/providers/saml/${encodeURIComponent(providerId)}`,
    params,
  )
}

/**
 * The Console's ACS URL, to register at the identity provider before the
 * provider exists here. Once it does, its `samlACSURL` says the same.
 */
export function samlACSURL(client: Client): string {
  return `${client.config.endpoint}/account/sessions/sso/saml/callback`
}

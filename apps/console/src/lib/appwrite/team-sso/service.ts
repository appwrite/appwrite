/**
 * Single sign-on URLs a client builds from its own configuration. The routes
 * themselves are the Console SDK's `teams.*SSODomain`, `teams.*SSOProvider`,
 * `teams.updateSSORequired` and `account.listSSOProviders`.
 */

import type { Client } from '@appwrite.io/console'

import { ssoSignInURL } from '@/lib/sso-shared-url'

/**
 * The single sign-on callback an identity provider sends people back to. The
 * Console's is `/account/sessions/sso/callback`; a project's carries its ID,
 * `/account/sessions/sso/callback/<projectId>`, as its app's users sign in to
 * that project, and an environment's adds its own,
 * `/account/sessions/sso/callback/<projectId>/<environmentId>`.
 */
export function ssoCallbackURL(
  endpoint: string,
  project: string,
  environment?: string,
): string {
  const callback = `${endpoint}/account/sessions/sso/callback`
  if (!project || project === 'console') return callback
  const projectCallback = `${callback}/${encodeURIComponent(project)}`
  return environment
    ? `${projectCallback}/${encodeURIComponent(environment)}`
    : projectCallback
}

/**
 * Redirect URI to register at the identity provider: the single sign-on
 * callback of the project or environment `client` is for (the Console's for
 * `console`). The Console selects an environment with the header alone, so
 * that is where it is read from.
 */
export function ssoRedirectURL(client: Client): string {
  return ssoCallbackURL(
    client.config.endpoint,
    client.config.project,
    client.headers['X-Appwrite-Environment'],
  )
}

/**
 * Where the browser goes to sign in through `providerId` on `client`'s
 * project. Without `success`, the API lands the person in the provider's
 * organization.
 */
export function ssoProviderSignInURL(
  client: Client,
  providerId: string,
  success: string | undefined,
  failure: string,
): string {
  return ssoSignInURL(
    client.config.endpoint,
    client.config.project,
    providerId,
    success,
    failure,
  )
}

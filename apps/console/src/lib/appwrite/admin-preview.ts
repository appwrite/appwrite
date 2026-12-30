import { Client, Waf, type Models } from '@appwrite.io/console'
import { getActiveLanguage } from '@/lib/i18n/active-language'
import { sdk } from './sdk'

/**
 * Admin API routes Cloud serves before a Console SDK release has them: the
 * pinned `@appwrite.io/console` predates them. Each takes the parameters of
 * the SDK method it stands in for, so once a release carries them, call
 * `sdk.forAdmin().createOrganizationMembership()` and the rest instead and
 * delete this file.
 */

const wafServices = new Map<string, Waf>()

/** Icon the notification center shows a notification with. */
export type NotificationType = 'info' | 'warning' | 'error'

function call<T>(
  method: 'post' | 'patch' | 'delete',
  path: string,
  payload: Record<string, unknown>,
): Promise<T> {
  // The Admin service's own client: the manager region, never impersonating.
  const { client } = sdk.forAdmin()
  return client.call(
    method,
    new URL(client.config.endpoint + path),
    {
      'X-Appwrite-Project': client.config.project,
      'content-type': 'application/json',
      accept: 'application/json',
    },
    payload,
  )
}

export const adminPreview = {
  /**
   * The Console's own WAF rules, on `/v1/admin/waf/rules`. Cloud serves each
   * admin route by extending its project route (`/v1/waf/rules`), so the
   * params, models and method names are the same: the project `Waf` service
   * on a client whose endpoint ends in `/admin` calls exactly these routes.
   */
  waf(): Waf {
    const { config } = sdk.forAdmin().client
    const endpoint = `${config.endpoint}/admin`
    let waf = wafServices.get(endpoint)
    if (!waf) {
      const client = new Client()
        .setEndpoint(endpoint)
        .setProject(config.project)
        .setLocale(getActiveLanguage())
      waf = new Waf(client)
      wafServices.set(endpoint, waf)
    }
    return waf
  },

  /**
   * `POST /v1/admin/organizations/:organizationId/memberships`: the console
   * user joins confirmed, with no invitation or email. A pending invitation of
   * the same user is confirmed with these roles instead.
   */
  createOrganizationMembership(params: {
    organizationId: string
    userId: string
    roles: string[]
    reason: string
  }): Promise<Models.Membership> {
    const { organizationId, ...payload } = params
    return call(
      'post',
      `/admin/organizations/${encodeURIComponent(organizationId)}/memberships`,
      payload,
    )
  },

  /**
   * `PATCH /v1/admin/organizations/:organizationId/memberships/:membershipId`:
   * replaces the member's roles. Taking the role from the last confirmed
   * owner is refused.
   */
  updateOrganizationMembership(params: {
    organizationId: string
    membershipId: string
    roles: string[]
    reason: string
  }): Promise<Models.Membership> {
    const { organizationId, membershipId, ...payload } = params
    return call(
      'patch',
      `/admin/organizations/${encodeURIComponent(organizationId)}/memberships/${encodeURIComponent(membershipId)}`,
      payload,
    )
  },

  /**
   * `POST /v1/admin/notifications`: one console user's notification center,
   * and a push to every phone they are signed in to the mobile app on.
   * Delivered in the background and cannot be taken back.
   */
  createNotification(params: {
    userId: string
    title: string
    body: string
    reason: string
    type?: NotificationType
  }): Promise<Record<string, never>> {
    return call('post', '/admin/notifications', params)
  },

  /**
   * `PATCH /v1/admin/invoices/:invoiceId/status`: an unpaid subscription
   * invoice is written off and its credits given back. The organization is
   * unblocked unless another unpaid invoice still blocks it.
   */
  cancelInvoice(params: {
    invoiceId: string
    reason: string
  }): Promise<Models.Invoice> {
    return call(
      'patch',
      `/admin/invoices/${encodeURIComponent(params.invoiceId)}/status`,
      { status: 'cancelled', reason: params.reason },
    )
  },

  /**
   * `DELETE /v1/admin/users/:userId/password`: the password stops working,
   * pending password recoveries are cancelled and every session ends. The
   * user sets a new password through password recovery. No email is sent.
   */
  deleteUserPassword(params: {
    userId: string
    reason: string
  }): Promise<Models.User> {
    const { userId, ...payload } = params
    return call(
      'delete',
      `/admin/users/${encodeURIComponent(userId)}/password`,
      payload,
    )
  },

  /**
   * `DELETE /v1/admin/users/:userId/sessions`: every session ends. The
   * password, MFA and keys stay.
   */
  deleteUserSessions(params: {
    userId: string
    reason: string
  }): Promise<Record<string, never>> {
    const { userId, ...payload } = params
    return call(
      'delete',
      `/admin/users/${encodeURIComponent(userId)}/sessions`,
      payload,
    )
  },

  /**
   * `DELETE /v1/admin/users/:userId/mfa`: authenticators and recovery codes
   * are deleted, MFA is turned off and every session ends.
   */
  deleteUserMFA(params: {
    userId: string
    reason: string
  }): Promise<Models.User> {
    const { userId, ...payload } = params
    return call(
      'delete',
      `/admin/users/${encodeURIComponent(userId)}/mfa`,
      payload,
    )
  },

  /** `PATCH /v1/admin/users/:userId/email-verification`. No email is sent. */
  updateUserEmailVerification(params: {
    userId: string
    emailVerification: boolean
    reason: string
  }): Promise<Models.User> {
    const { userId, ...payload } = params
    return call(
      'patch',
      `/admin/users/${encodeURIComponent(userId)}/email-verification`,
      payload,
    )
  },
}

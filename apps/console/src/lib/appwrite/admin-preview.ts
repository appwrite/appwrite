import type { Models } from '@appwrite.io/console'
import { sdk } from './sdk'

/**
 * Admin API routes Cloud serves before a Console SDK release has them: the
 * pinned `@appwrite.io/console` predates them. Each takes the parameters of
 * the SDK method it stands in for, so once a release carries them, call
 * `sdk.forAdmin().createOrganizationMembership()` and the rest instead and
 * delete this file.
 */

/** Icon the notification center shows a notification with. */
export type NotificationType = 'info' | 'warning' | 'error'

function call<T>(
  method: 'post' | 'patch',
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
}

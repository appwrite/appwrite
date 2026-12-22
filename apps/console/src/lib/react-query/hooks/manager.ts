/**
 * React Query hooks for the Manager (moderation) service.
 *
 * The Manager SDK is only usable by console operators with the `impersonator`
 * flag; calls made by other accounts will fail at the API layer.
 *
 * Exposes:
 * - updateUserStatus                  - block/unblock a console user
 * - updateOrganizationStatus          - block/unblock an organization
 */

import { useMutation, type UseMutationOptions } from '@tanstack/react-query'
import type { Models, Manager } from '@appwrite.io/console'
import { sdk } from '@/lib/appwrite/sdk'

export type UpdateUserStatusParams = {
  status: boolean
  userId?: string
  email?: string
  reason?: string
}

/** Block or unblock a console account. */
export function updateConsoleUserStatus(params: UpdateUserStatusParams) {
  return sdk.forConsole.manager.updateUserStatus({
    status: params.status,
    userId: params.userId?.trim() || undefined,
    email: params.email?.trim() || undefined,
    reason: params.reason?.trim() || undefined,
  })
}

export function useUpdateUserStatus(
  options?: Omit<
    UseMutationOptions<Models.User, unknown, UpdateUserStatusParams>,
    'mutationFn'
  >,
) {
  return useMutation({
    mutationFn: updateConsoleUserStatus,
    ...options,
  })
}

export type UpdateOrganizationStatusParams = {
  teamId: string
  status: boolean
  reason?: string
}

// TODO: drop once the console SDK ships `manager.updateOrganizationStatus` (appwrite-labs/cloud#6118).
type ManagerWithOrganizationStatus = Manager & {
  updateOrganizationStatus(
    params: UpdateOrganizationStatusParams,
  ): Promise<Models.Organization>
}

/** Block or unblock an organization. */
export function updateOrganizationStatus(params: UpdateOrganizationStatusParams) {
  const manager = sdk.forConsole.manager as ManagerWithOrganizationStatus
  return manager.updateOrganizationStatus({
    teamId: params.teamId.trim(),
    status: params.status,
    reason: params.reason?.trim() || undefined,
  })
}

export function useUpdateOrganizationStatus(
  options?: Omit<
    UseMutationOptions<
      Models.Organization,
      unknown,
      UpdateOrganizationStatusParams
    >,
    'mutationFn'
  >,
) {
  return useMutation({
    mutationFn: updateOrganizationStatus,
    ...options,
  })
}

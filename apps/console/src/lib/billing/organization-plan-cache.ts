import type { QueryClient } from '@tanstack/react-query'
import type { Models } from '@appwrite.io/console'
import { isPaymentAuthentication } from '@/lib/billing/addons'
import { resolveBillingPlanRecord } from '@/lib/utils/plan-filter'
import {
  billingPlansQueryOptions,
  organizationPlanQueryOptions,
  organizationQueryOptions,
  organizationsQueryOptions,
} from '@/lib/react-query/hooks'

/**
 * The query cache around a plan change on the upgrade page: what the
 * organization pages read must show the new plan the moment the page leaves,
 * even while the API still reports the old one.
 */

/** A create, update or validate response that is the organization itself. */
export function isOrganizationWriteResult(
  value: unknown,
): value is Models.Organization {
  return (
    !!value &&
    typeof value === 'object' &&
    typeof (value as { $id?: unknown }).$id === 'string' &&
    !isPaymentAuthentication(value)
  )
}

function catalogPlanForId(
  queryClient: QueryClient,
  planId: string | undefined,
): Models.BillingPlan | undefined {
  if (!planId) return undefined
  const catalog = queryClient.getQueryData<{
    plans?: Record<string, Models.BillingPlan>
  }>(billingPlansQueryOptions().queryKey)
  return resolveBillingPlanRecord(planId, catalog?.plans) as
    | Models.BillingPlan
    | undefined
}

/** Puts a just-created organization in the cache before the list has it. */
export function seedCreatedOrganization(
  queryClient: QueryClient,
  createdOrg: { $id: string; name?: string; [key: string]: unknown },
) {
  queryClient.setQueryData(['organization', createdOrg.$id], createdOrg)
  queryClient.setQueryData(
    ['organizations', 'console'],
    (
      previous:
        | { teams?: Array<{ $id: string }>; total?: number }
        | undefined,
    ) => {
      const teams = previous?.teams ?? []
      if (teams.some((team) => team.$id === createdOrg.$id)) {
        return previous
      }
      return {
        ...previous,
        teams: [...teams, createdOrg],
        total: (previous?.total ?? teams.length) + 1,
      }
    },
  )
}

/**
 * Refreshes everything billing shows for `organizationId` after its plan
 * changed, seeding the organization and its plan so nothing flashes the old
 * plan while the API catches up.
 */
export async function refreshOrganizationBilling(
  queryClient: QueryClient,
  organizationId: string,
  seedOrganization?: Models.Organization,
  targetPlanId?: string,
) {
  // Drop in-flight org/plan refetches started by mutation onSuccess
  // (those often still see Free while 3DS / validate is in progress).
  await Promise.all([
    queryClient.cancelQueries({
      queryKey: ['organization', organizationId],
    }),
    queryClient.cancelQueries({
      queryKey: ['organization', 'plan', organizationId],
    }),
    queryClient.cancelQueries({
      queryKey: ['organizations', 'console'],
    }),
  ])

  if (seedOrganization?.$id) {
    queryClient.setQueryData(
      ['organization', seedOrganization.$id],
      seedOrganization,
    )
  }

  // Member/project limits read this query. Seed from the plan catalog so
  // seats unlock even if getPlan still returns the previous Free plan.
  const planId = targetPlanId || seedOrganization?.billingPlan
  const catalogPlan = catalogPlanForId(queryClient, planId)
  if (catalogPlan) {
    queryClient.setQueryData(
      ['organization', 'plan', organizationId],
      catalogPlan,
    )
  }

  // Critical path: always populate/refresh these so the destination org page
  // never mounts without the new org (avoids a bounce back to /upgrade).
  // fetchQuery is required for organization detail after create: refetchQueries
  // is a no-op when that query has never been observed.
  const [fetchedOrganization, , fetchedPlan] = await Promise.all([
    queryClient.fetchQuery(organizationQueryOptions(organizationId)),
    queryClient.fetchQuery(organizationsQueryOptions()),
    queryClient
      .fetchQuery(organizationPlanQueryOptions(organizationId))
      .catch(() => undefined),
  ])

  // List/get can lag the plan write. Keep the validate/update payload when
  // it already has the new billingPlan so billing settings doesn't flash Free.
  if (
    seedOrganization?.billingPlan &&
    fetchedOrganization?.billingPlan !== seedOrganization.billingPlan
  ) {
    queryClient.setQueryData(
      ['organization', organizationId],
      seedOrganization,
    )
    queryClient.setQueryData(
      ['organizations', 'console'],
      (
        previous:
          | { teams?: Array<{ $id: string }>; total?: number }
          | undefined,
      ) => {
        if (!previous?.teams) return previous
        return {
          ...previous,
          teams: previous.teams.map((team) =>
            team.$id === organizationId
              ? { ...team, ...seedOrganization }
              : team,
          ),
        }
      },
    )
  }

  // getPlan can lag the same way. Keep catalog seats/limits so invite
  // and member-limit UI unlock without a hard reload.
  if (catalogPlan && fetchedPlan?.$id !== catalogPlan.$id) {
    queryClient.setQueryData(
      ['organization', 'plan', organizationId],
      catalogPlan,
    )
  }

  // Supporting billing data: never fail the setup flow if these error.
  await Promise.allSettled([
    queryClient.refetchQueries({
      queryKey: ['organization-usage', organizationId],
      type: 'all',
    }),
    queryClient.refetchQueries({
      queryKey: ['organization-projects', organizationId],
      type: 'all',
    }),
    queryClient.refetchQueries({
      queryKey: ['projects', 'active', organizationId],
      type: 'all',
    }),
    queryClient.refetchQueries({
      queryKey: ['projects', 'pinned', organizationId],
      type: 'all',
    }),
    queryClient.refetchQueries({
      queryKey: ['billing-aggregation', 'organization', organizationId],
      type: 'all',
    }),
    queryClient.refetchQueries({
      queryKey: ['invoices', 'organization', organizationId],
      type: 'all',
    }),
    queryClient.refetchQueries({
      queryKey: ['credits', 'organization', organizationId],
      type: 'all',
    }),
    queryClient.refetchQueries({
      queryKey: ['payment-method', 'organization', organizationId],
      type: 'all',
    }),
    queryClient.refetchQueries({
      queryKey: ['payment-methods', 'account'],
      type: 'all',
    }),
    queryClient.refetchQueries({
      queryKey: ['billing-addresses', 'account'],
      type: 'all',
    }),
    queryClient.refetchQueries({
      queryKey: ['billing-address'],
      type: 'all',
    }),
  ])
}

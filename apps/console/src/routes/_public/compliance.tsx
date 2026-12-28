import { createFileRoute, redirect } from '@tanstack/react-router'
import type { QueryClient } from '@tanstack/react-query'
import { z } from 'zod'
import { RequireAuth } from '@/components/global/auth/RequireAuth'
import { View } from '@/components/pages/compliance/View'
import {
  ADDON_KEY_BAA,
  ADDON_KEY_SSO_ORG,
  planSupportsAddon,
  type SupportedAddonKey,
} from '@/lib/billing/addons'
import { getActiveProfileFeatures } from '@/lib/console-profiles'
import {
  billingPlansQueryOptions,
  ensureConsoleAccountQueryData,
  organizationAddonPriceQueryOptions,
  organizationAddonsQueryOptions,
  organizationPlanQueryOptions,
  organizationScopesQueryOptions,
  organizationsQueryOptions,
} from '@/lib/react-query/hooks'
import { pageTitle } from '@/lib/utils/page-title'

const complianceSearchSchema = z.object({
  /** Organization to list first, for links sent to one customer. */
  orgId: z.string().optional().catch(undefined),
})

/**
 * Organizations whose rows the loader waits for. Rows past it load in the
 * background, so an account in dozens of organizations still opens quickly.
 */
const BLOCKING_ORGANIZATIONS = 12

async function prefetchOrganizationCompliance(
  queryClient: QueryClient,
  organizationId: string,
) {
  const [plan] = await Promise.all([
    queryClient
      .ensureQueryData(organizationPlanQueryOptions(organizationId))
      .catch(() => null),
    queryClient
      .ensureQueryData(organizationAddonsQueryOptions(organizationId))
      .catch(() => null),
    getActiveProfileFeatures().orgRoles
      ? queryClient
          .ensureQueryData(organizationScopesQueryOptions(organizationId))
          .catch(() => null)
      : null,
  ])
  // Prices of the add-ons its plan sells, for the active state and the dialogs
  const offered: SupportedAddonKey[] = getActiveProfileFeatures().sso
    ? [ADDON_KEY_BAA, ADDON_KEY_SSO_ORG]
    : [ADDON_KEY_BAA]
  const keys = offered.filter((key) => planSupportsAddon(plan, key))
  await Promise.all(
    keys.map((key) =>
      queryClient
        .ensureQueryData(organizationAddonPriceQueryOptions(organizationId, key))
        .catch(() => null),
    ),
  )
}

export const Route = createFileRoute('/_public/compliance')({
  validateSearch: complianceSearchSchema,
  head: () => ({ meta: [{ title: pageTitle('Compliance') }] }),
  beforeLoad: () => {
    const features = getActiveProfileFeatures()
    if (!features.billing || !features.compliance) {
      throw redirect({ to: '/console', replace: true })
    }
  },
  loader: async ({ context, location }) => {
    if (typeof window === 'undefined') return

    const { queryClient } = context
    const account = await ensureConsoleAccountQueryData(queryClient)
    if (!account) return

    const [organizations] = await Promise.all([
      queryClient.ensureQueryData(organizationsQueryOptions()),
      queryClient.ensureQueryData(billingPlansQueryOptions()),
    ])

    const requested = (location.search as { orgId?: string }).orgId
    const ids = (organizations.teams ?? []).map((team) => team.$id)
    const ordered = requested
      ? [
          ...ids.filter((id) => id === requested),
          ...ids.filter((id) => id !== requested),
        ]
      : ids

    for (const id of ordered.slice(BLOCKING_ORGANIZATIONS)) {
      void prefetchOrganizationCompliance(queryClient, id)
    }
    await Promise.all(
      ordered
        .slice(0, BLOCKING_ORGANIZATIONS)
        .map((id) => prefetchOrganizationCompliance(queryClient, id)),
    )
  },
  component: CompliancePage,
})

function CompliancePage() {
  return (
    <RequireAuth>
      <View />
    </RequireAuth>
  )
}

import { createFileRoute, redirect } from '@tanstack/react-router'
import { ensureConsoleAccountQueryData } from '@/lib/react-query/hooks/console-account'
import { readOnboardingVariant } from '@/lib/onboarding/variant'
import {
  organizationOverviewProjectsParamsFromUrl,
  prefetchOrganizationOverviewData,
} from '@/lib/organization-overview-prefetch'
import { urlFromRouterLocation } from '@/lib/table-filters/router-url'
import { pageTitle } from '@/lib/utils/page-title'

export const Route = createFileRoute('/_public/organizations/$orgId/')({
  head: () => ({ meta: [{ title: pageTitle('Organization') }] }),
  // New accounts land here after sign-up and verification (and on every later
  // visit to `/`): send them through the onboarding flow until they finish it.
  beforeLoad: async ({ params, context }) => {
    if (typeof window === 'undefined') return
    // The sign-up flow runs only where Debug → Onboarding picked it.
    const variant = readOnboardingVariant()
    if (variant !== 'signup') return
    const [
      { isOnboardingSimulationActive },
      { shouldOpenOnboarding, ONBOARDING_PATH },
    ] = await Promise.all([
      import('@/lib/onboarding/simulation'),
      import('@/lib/onboarding/flow'),
    ])
    // A simulation previews the flow; leaving it returns to the console
    // instead of sending a new account back into /onboarding.
    if (isOnboardingSimulationActive()) return
    const account = await ensureConsoleAccountQueryData(context.queryClient)
    if (shouldOpenOnboarding(account, variant)) {
      throw redirect({
        to: ONBOARDING_PATH,
        search: { org: params.orgId },
        replace: true,
      })
    }
  },
  loader: async ({ params, context, location }) => {
    if (typeof window === 'undefined') {
      return
    }

    const { orgId } = params
    const { queryClient } = context

    if (orgId) {
      await prefetchOrganizationOverviewData(
        queryClient,
        orgId,
        organizationOverviewProjectsParamsFromUrl(
          urlFromRouterLocation(location),
        ),
      )
    }
  },
  component: OrgOverviewIndexPage,
})

// Index route doesn't need to render anything - parent OrgOverview handles the content
function OrgOverviewIndexPage() {
  return null
}

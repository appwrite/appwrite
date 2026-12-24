import { createFileRoute, redirect } from '@tanstack/react-router'
import { z } from 'zod'
import { RequireAuth } from '@/components/global/auth/RequireAuth'
import { View } from '@/components/pages/onboarding/View'
import { getActiveProfileFeatures } from '@/lib/console-profiles'
import { resolvePostAuthOrganizationId } from '@/lib/ensure-personal-org'
import { requiresConsoleEmailVerification } from '@/lib/post-auth-navigation'
import { ensureConsoleAccountQueryData } from '@/lib/react-query/hooks/console-account'
import { prefetchVisitorCountry } from '@/lib/react-query/hooks/locale'
import { organizationScopesQueryOptions } from '@/lib/react-query/hooks/organizations'
import { activeProjectsQueryOptions } from '@/lib/react-query/hooks/projects'
import { fetchRegions } from '@/lib/react-query/hooks/regions'
import { LONG_STALE_TIME } from '@/lib/react-query/hooks/constants'
import { pageTitle } from '@/lib/utils/page-title'
import { ONBOARDING_PROJECTS_LIMIT } from '@/lib/onboarding/flow'
import { readOnboardingVariant } from '@/lib/onboarding/variant'

const onboardingSearchSchema = z.object({
  step: z
    .enum(['community', 'source', 'role', 'project', 'connect'])
    .optional(),
  /** Organization the flow creates the first project in. */
  org: z.string().optional(),
})

export const Route = createFileRoute('/_public/onboarding')({
  validateSearch: onboardingSearchSchema,
  head: () => ({ meta: [{ title: pageTitle('Welcome') }] }),
  beforeLoad: async ({ context }) => {
    if (typeof window === 'undefined') return
    const [{ isOnboardingSimulationActive }, { canViewOnboarding }] =
      await Promise.all([
        import('@/lib/onboarding/simulation'),
        import('@/lib/onboarding/flow'),
      ])
    // Debug → Onboarding simulates a new account on any account.
    if (isOnboardingSimulationActive()) return
    const account = await ensureConsoleAccountQueryData(context.queryClient)
    // Signed out: RequireAuth sends the visitor to sign in.
    if (!account) return
    if (requiresConsoleEmailVerification(account)) {
      throw redirect({ to: '/verify-email', replace: true })
    }
    if (!canViewOnboarding(account, readOnboardingVariant())) {
      throw redirect({ to: '/console', replace: true })
    }
  },
  loaderDeps: ({ search }) => ({ org: search.org }),
  loader: async ({ context, deps }) => {
    if (typeof window === 'undefined') return { orgId: null }
    const { queryClient } = context
    const account = await ensureConsoleAccountQueryData(queryClient)
    if (!account) return { orgId: null }

    const orgId =
      deps.org ??
      (await resolvePostAuthOrganizationId(account, queryClient).catch(
        () => null,
      ))
    const features = getActiveProfileFeatures()

    // The project step needs the organization's projects, the account's role,
    // and the regions; prefetch them so the step paints complete.
    await Promise.all([
      orgId
        ? queryClient
            .ensureQueryData(
              activeProjectsQueryOptions(orgId, 0, ONBOARDING_PROJECTS_LIMIT),
            )
            .catch(() => undefined)
        : undefined,
      orgId && features.orgRoles
        ? queryClient
            .ensureQueryData(organizationScopesQueryOptions(orgId))
            .catch(() => undefined)
        : undefined,
      features.multiRegion
        ? queryClient
            .ensureQueryData({
              queryKey: ['regions'],
              queryFn: fetchRegions,
              staleTime: LONG_STALE_TIME,
            })
            .catch(() => undefined)
        : undefined,
      prefetchVisitorCountry(queryClient).catch(() => undefined),
    ])

    return { orgId }
  },
  component: OnboardingPage,
})

function OnboardingPage() {
  const { orgId } = Route.useLoaderData()
  const { step } = Route.useSearch()
  return (
    <RequireAuth>
      <View orgId={orgId} step={step} />
    </RequireAuth>
  )
}

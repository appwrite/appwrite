import { useEffect } from 'react'
import { useLocation, useMatches } from '@tanstack/react-router'
import { useQuery } from '@tanstack/react-query'
import type { Models } from '@appwrite.io/console'
import { useAuth } from '@/components/global/auth/RequireAuth'
import { useI18n } from '@/lib/i18n'
import {
  getAnalyticsPlanFromBillingId,
  getAnalyticsRoutePath,
  getAnalyticsRouteTemplate,
  getAnalyticsSurface,
  noteAnalyticsRoute,
  setAnalyticsSessionProps,
  trackEvent,
  trackPageView,
} from '@/lib/analytics'
import { loadPlausibleScript } from '@/lib/cookie-consent/load-tracking-scripts'
import { LONG_STALE_TIME } from '@/lib/react-query/hooks/constants'
import { REWIND_EVENTS, takeRewindSignUp } from '@/lib/rewind/analytics'
import { getConsoleRouteIds } from '@/lib/utils/page-title'

/**
 * Keeps Plausible session custom properties (auth, plan, lang) in sync,
 * records pageviews, and notes every page change so a page can say which one
 * came before it.
 *
 * Marketing and docs must not wait on `account.get`. That 401 round trip
 * delayed the first `/home` pageview until after most bounce visitors had
 * already left. Console / account / auth still wait so `auth` / `plan` are
 * correct. Org plan is still synced onto later events as soon as it loads.
 */
export function AnalyticsSessionPropsSync() {
  const location = useLocation()
  const matches = useMatches()
  const leafRoute = matches[matches.length - 1]
  const { account, isAuthenticated, isFetched } = useAuth()
  const { language } = useI18n()
  const accountUser = account as Models.User | undefined

  const { projectId, orgId: orgIdFromUrl } = getConsoleRouteIds(
    location.pathname,
  )
  const { data: project, isLoading: projectLoading } = useQuery({
    queryKey: ['project', projectId],
    queryFn: async () => {
      const { fetchProject } = await import('@/lib/react-query/hooks/projects')
      return fetchProject(projectId!)
    },
    enabled: !!projectId && typeof window !== 'undefined',
    staleTime: LONG_STALE_TIME,
    gcTime: LONG_STALE_TIME,
    retry: false,
    refetchOnMount: false,
    refetchOnWindowFocus: false,
    refetchOnReconnect: false,
  })

  const currentOrgId = projectId
    ? (project?.teamId ?? undefined)
    : (orgIdFromUrl ??
      (accountUser?.prefs?.organization as string | undefined))

  // On project routes, wait for project so teamId (org) is known before plan.
  const orgIdResolved = !projectId || !isAuthenticated || !projectLoading

  const { data: orgPlan } = useQuery({
    queryKey: ['organization', 'plan', currentOrgId],
    queryFn: async () => {
      const { fetchOrganizationPlan } = await import(
        '@/lib/react-query/hooks/organizations'
      )
      return fetchOrganizationPlan(currentOrgId!)
    },
    enabled:
      isAuthenticated &&
      orgIdResolved &&
      !!currentOrgId &&
      typeof window !== 'undefined',
    staleTime: LONG_STALE_TIME,
    gcTime: LONG_STALE_TIME,
    retry: false,
    refetchOnMount: false,
    refetchOnWindowFocus: false,
    refetchOnReconnect: false,
  })

  const auth = isFetched && isAuthenticated ? 'user' : 'guest'
  const plan =
    auth === 'guest'
      ? 'none'
      : getAnalyticsPlanFromBillingId(orgPlan?.$id)

  setAnalyticsSessionProps({
    auth,
    plan,
    lang: language,
  })

  const routePath = getAnalyticsRoutePath(
    leafRoute?.routeId,
    location.pathname,
  )
  const routeTemplate = getAnalyticsRouteTemplate(
    leafRoute?.routeId,
    location.pathname,
  )
  const surface = getAnalyticsSurface(routePath)
  const waitForAuth =
    surface === 'console' || surface === 'account' || surface === 'auth'
  const authGate = waitForAuth ? isFetched : true

  // Not behind the auth gate: a page opened before auth loads still came
  // from somewhere.
  useEffect(() => {
    noteAnalyticsRoute(routeTemplate)
  }, [routeTemplate])

  useEffect(() => {
    loadPlausibleScript()
    if (typeof window === 'undefined' || !authGate) return

    // Records the Appwrite Analytics pageview too, so it can't wait on Plausible
    // being configured; trackPageView skips Plausible itself when it isn't.
    trackPageView(routePath)
  }, [authGate, routePath])

  // Wherever the sign-up ends up, not only back on Rewind.
  const createdAt = isAuthenticated ? accountUser?.$createdAt : undefined
  useEffect(() => {
    if (!createdAt) return
    const from = takeRewindSignUp(createdAt)
    if (from) trackEvent(REWIND_EVENTS.signedUp, { from }, { routePath })
  }, [createdAt, routePath])

  return null
}

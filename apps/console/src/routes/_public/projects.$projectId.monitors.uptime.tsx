import { useCallback } from 'react'
import { createFileRoute, redirect, useNavigate } from '@tanstack/react-router'
import { z } from 'zod'
import {
  View,
  defaultUptimeRange,
} from '@/components/pages/projects/$projectId/monitors/uptime/View'
import { DEFAULT_UPTIME_TARGET, uptimeTarget } from '@/lib/alerts/uptime'
import { getActiveProfileFeatures } from '@/lib/console-profiles'
import { uptimeAlertsQueryOptions } from '@/lib/react-query/hooks'
import { pageTitle } from '@/lib/utils/page-title'

/** `?target=99.95` keeps the SLA target in the link, so a shared view reads the same. */
const searchSchema = z.object({
  target: z.coerce.number().optional().catch(undefined),
})

export const Route = createFileRoute(
  '/_public/projects/$projectId/monitors/uptime',
)({
  validateSearch: searchSchema,
  beforeLoad: ({ params }) => {
    // Feature overrides live in localStorage, so only the client can resolve them.
    if (typeof window === 'undefined') return
    if (!getActiveProfileFeatures().uptime) {
      throw redirect({
        to: '/projects/$projectId/monitors',
        params: { projectId: params.projectId },
        replace: true,
      })
    }
  },
  head: () => ({ meta: [{ title: pageTitle('Uptime', 'Monitors') }] }),
  loader: async ({ params, context }) => {
    if (typeof window === 'undefined') return
    // The layout has cached the project and its monitors, so the region is set.
    // The default period's alerts load with the page, so its figures paint at once.
    const { from, to } = defaultUptimeRange()
    await context.queryClient
      .ensureQueryData(uptimeAlertsQueryOptions(params.projectId, from, to))
      .catch(() => undefined)
  },
  component: UptimePage,
})

function UptimePage() {
  const { projectId } = Route.useParams()
  const search = Route.useSearch()
  const navigate = useNavigate()

  const onTargetChange = useCallback(
    (target: number) =>
      void navigate({
        to: '/projects/$projectId/monitors/uptime',
        params: { projectId },
        search:
          target === DEFAULT_UPTIME_TARGET
            ? {}
            : { target: parseFloat((target * 100).toFixed(2)) },
        replace: true,
      }),
    [navigate, projectId],
  )

  return (
    <View
      projectId={projectId}
      target={uptimeTarget(search.target)}
      onTargetChange={onTargetChange}
    />
  )
}

import { useCallback } from 'react'
import { createFileRoute, redirect, useNavigate } from '@tanstack/react-router'
import { z } from 'zod'
import { alertsInfiniteQueryOptions } from '@/lib/react-query/hooks'
import { AlertHistory } from '@/components/pages/projects/$projectId/monitors/alerts/AlertHistory'
import { AlertsFiredChart } from '@/components/pages/projects/$projectId/monitors/alerts/AlertsFiredChart'
import { pageTitle } from '@/lib/utils/page-title'

/**
 * `?alert=` is the alert whose drawer is open, so a link to it can be shared
 * and alert emails open it. Links from before monitors (`?rule=`, `?metric=`)
 * belong to the Monitors page.
 */
const searchSchema = z.object({
  alert: z.string().optional().catch(undefined),
  rule: z.string().optional().catch(undefined),
  metric: z.string().optional().catch(undefined),
  resourceType: z.string().optional().catch(undefined),
  resourceId: z.string().optional().catch(undefined),
  threshold: z.coerce.number().optional().catch(undefined),
})

export const Route = createFileRoute(
  '/_public/projects/$projectId/monitors/alerts',
)({
  validateSearch: searchSchema,
  beforeLoad: ({ params, search }) => {
    if (search.rule || search.metric) {
      const { rule, metric, resourceType, resourceId, threshold } = search
      throw redirect({
        to: '/projects/$projectId/monitors',
        params,
        search: rule
          ? { monitor: rule }
          : { metric, resourceType, resourceId, threshold },
        replace: true,
      })
    }
  },
  head: () => ({ meta: [{ title: pageTitle('Alerts', 'Monitors') }] }),
  loader: async ({ params, context }) => {
    if (typeof window === 'undefined') return
    // The layout has cached the project, so its region is set for this call.
    // The feed's first page, the "All" filter, so it renders without a skeleton.
    await context.queryClient.ensureInfiniteQueryData(
      alertsInfiniteQueryOptions(params.projectId),
    )
  },
  component: AlertsPage,
})

function AlertsPage() {
  const { projectId } = Route.useParams()
  const search = Route.useSearch()
  const navigate = useNavigate()

  // Opening and closing an alert rewrite the link in place, not the history.
  const onOpenAlertChange = useCallback(
    (alert: string | undefined) => {
      void navigate({
        to: '/projects/$projectId/monitors/alerts',
        params: { projectId },
        search: alert ? { alert } : {},
        replace: true,
      })
    },
    [navigate, projectId],
  )

  return (
    <div className="space-y-6">
      <AlertsFiredChart projectId={projectId} />
      <AlertHistory
        projectId={projectId}
        openAlertId={search.alert}
        onOpenAlertChange={onOpenAlertChange}
      />
    </div>
  )
}

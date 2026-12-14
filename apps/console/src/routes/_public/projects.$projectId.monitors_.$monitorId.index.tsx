import { useCallback } from 'react'
import { createFileRoute, useNavigate } from '@tanstack/react-router'
import { z } from 'zod'
import { MonitorOverview } from '@/components/pages/projects/$projectId/monitors/$monitorId/Overview'

/** `?alert=` is the alert whose drawer is open, so a link to it can be shared. */
const searchSchema = z.object({
  alert: z.string().optional().catch(undefined),
})

export const Route = createFileRoute(
  '/_public/projects/$projectId/monitors_/$monitorId/',
)({
  validateSearch: searchSchema,
  component: MonitorOverviewPage,
})

function MonitorOverviewPage() {
  const { projectId, monitorId } = Route.useParams()
  const search = Route.useSearch()
  const navigate = useNavigate()

  // Opening and closing an alert rewrite the link in place, not the history.
  const onOpenAlertChange = useCallback(
    (alert: string | undefined) => {
      void navigate({
        to: '/projects/$projectId/monitors/$monitorId',
        params: { projectId, monitorId },
        search: alert ? { alert } : {},
        replace: true,
      })
    },
    [navigate, projectId, monitorId],
  )

  return (
    <MonitorOverview
      projectId={projectId}
      monitorId={monitorId}
      openAlertId={search.alert}
      onOpenAlertChange={onOpenAlertChange}
    />
  )
}

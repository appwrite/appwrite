import { createFileRoute } from '@tanstack/react-router'
import { View } from '@/components/pages/projects/$projectId/messaging/View'
import {
  messagesQueryOptions,
  messagingChartQueryOptions,
  messagingDeliveryTotalsQueryOptions,
  providersQueryOptions,
  topicsQueryOptions,
} from '@/lib/react-query/hooks'
import { getActiveProfileFeatures } from '@/lib/console-profiles'
import { getStableUsageChartDateRange } from '@/lib/usage/usage-date-range'
import { DEFAULT_USAGE_CHART_INTERVAL } from '@/lib/usage/chart-interval'
import { DEFAULT_USAGE_LOG_RETENTION_HOURS } from '@/lib/usage/usage-log-retention'
import { pageTitle } from '@/lib/utils/page-title'

export const Route = createFileRoute('/_public/projects/$projectId/messaging/')(
  {
    head: () => ({ meta: [{ title: pageTitle('Overview', 'Messaging') }] }),
    loader: async ({ params, context }) => {
      if (typeof window === 'undefined') return

      const { queryClient } = context
      const { projectId } = params

      // Same first pages the Messages, Topics and Providers tabs open on, so
      // the overview and those tabs share one request each.
      const recentMessages = queryClient.ensureQueryData(
        messagesQueryOptions(projectId),
      )
      void queryClient.prefetchQuery(topicsQueryOptions(projectId))
      void queryClient.prefetchQuery(providersQueryOptions(projectId))
      await recentMessages

      // Usage fills in after navigation, so a slow usage API never delays the
      // overview.
      if (getActiveProfileFeatures().usageStats) {
        const usageDateRange = getStableUsageChartDateRange()
        for (const kind of ['messages', 'failed', 'targets'] as const) {
          void queryClient.prefetchQuery(
            messagingChartQueryOptions(
              kind,
              projectId,
              usageDateRange,
              DEFAULT_USAGE_CHART_INTERVAL,
              undefined,
              DEFAULT_USAGE_LOG_RETENTION_HOURS,
            ),
          )
        }
        void queryClient.prefetchQuery(
          messagingDeliveryTotalsQueryOptions(
            projectId,
            usageDateRange,
            undefined,
            DEFAULT_USAGE_LOG_RETENTION_HOURS,
          ),
        )
      }
    },
    component: MessagingIndexPage,
  },
)

function MessagingIndexPage() {
  return <View />
}

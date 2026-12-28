import { getMessagePreview } from '@/lib/messaging/message-preview'
import { createFileRoute } from '@tanstack/react-router'
import { View } from '@/components/pages/projects/$projectId/messaging/$messageId/View'
import {
  messageQueryOptions,
  prefetchMessageDetailData,
} from '@/lib/react-query/hooks'
import type { Models } from '@appwrite.io/console'
import { pageTitle, trimForPageTitle } from '@/lib/utils/page-title'

export const Route = createFileRoute(
  '/_public/projects/$projectId/messaging/$messageId/settings',
)({
  loader: async ({ params, context }) => {
    if (typeof window === 'undefined') {
      return
    }

    const { projectId, messageId } = params
    const { queryClient } = context

    if (projectId && messageId) {
      await prefetchMessageDetailData(queryClient, projectId, messageId)
      const message = queryClient.getQueryData<Models.Message>(
        messageQueryOptions(projectId, messageId).queryKey,
      )
      const preview = message && getMessagePreview(message)
      const messageTitle =
        message?.providerType === 'email' && preview
          ? trimForPageTitle(preview)
          : message?.providerType === 'sms'
            ? preview?.slice(0, 80)
            : preview
      return { messageTitle, message }
    }
  },
  head: ({ loaderData }) => ({
    meta: [
      {
        title: pageTitle(loaderData?.messageTitle ?? 'Message', 'Messaging'),
      },
    ],
  }),
  component: MessageSettingsPage,
})

function MessageSettingsPage() {
  const { messageId } = Route.useParams()
  const data = Route.useLoaderData()
  return (
    <View key={`message-${messageId}`} initialMessage={data?.message} />
  )
}

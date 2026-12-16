import { createFileRoute, redirect } from '@tanstack/react-router'

// Providers are the Gateway's first tab: its list lives at `/gateway`.
export const Route = createFileRoute(
  '/_public/projects/$projectId/gateway/providers/',
)({
  beforeLoad: ({ params }) => {
    throw redirect({
      to: '/projects/$projectId/gateway',
      params: { projectId: params.projectId },
      replace: true,
    })
  },
})

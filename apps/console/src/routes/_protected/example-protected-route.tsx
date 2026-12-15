import { useAuth } from '@/components/global/auth/RequireAuth'
import { createFileRoute } from '@tanstack/react-router'

export const Route = createFileRoute('/_protected/example-protected-route')({
  component: RouteComponent,
})

function RouteComponent() {
  const { account } = useAuth()
  return <div>Protected {account?.email}</div>
}

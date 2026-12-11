import { createFileRoute } from '@tanstack/react-router'
import { View } from '@/components/pages/admin/organizations/$organizationId/View'
import { pageTitle } from '@/lib/utils/page-title'

export const Route = createFileRoute('/_public/admin/organizations/$organizationId')({
  component: OrganizationPage,
  head: () => ({ meta: [{ title: pageTitle('Organization · Admin') }] }),
})

function OrganizationPage() {
  const { organizationId } = Route.useParams()
  return <View key={organizationId} organizationId={organizationId} />
}

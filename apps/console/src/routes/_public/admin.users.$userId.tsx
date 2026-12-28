import { createFileRoute } from '@tanstack/react-router'
import { View } from '@/components/pages/admin/users/$userId/View'
import { pageTitle } from '@/lib/utils/page-title'

export const Route = createFileRoute('/_public/admin/users/$userId')({
  component: UserPage,
  head: () => ({ meta: [{ title: pageTitle('User · Admin') }] }),
})

function UserPage() {
  const { userId } = Route.useParams()
  return <View key={userId} userId={userId} />
}

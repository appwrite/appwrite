import { createFileRoute } from '@tanstack/react-router'
import { View } from '@/components/pages/admin/projects/$projectId/View'
import { pageTitle } from '@/lib/utils/page-title'

export const Route = createFileRoute('/_public/admin/projects/$projectId')({
  component: ProjectPage,
  head: () => ({ meta: [{ title: pageTitle('Project · Admin') }] }),
})

function ProjectPage() {
  const { projectId } = Route.useParams()
  return <View key={projectId} projectId={projectId} />
}

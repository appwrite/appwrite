import { createFileRoute } from '@tanstack/react-router'
import { View } from '@/components/pages/admin/View'
import { pageTitle } from '@/lib/utils/page-title'

export const Route = createFileRoute('/_public/admin/')({
  component: View,
  head: () => ({ meta: [{ title: pageTitle('Dashboard · Admin') }] }),
})

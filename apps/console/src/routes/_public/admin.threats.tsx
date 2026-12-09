import { createFileRoute } from '@tanstack/react-router'
import { View } from '@/components/pages/admin/threats/View'
import { pageTitle } from '@/lib/utils/page-title'

export const Route = createFileRoute('/_public/admin/threats')({
  component: View,
  head: () => ({ meta: [{ title: pageTitle('Threats · Admin') }] }),
})

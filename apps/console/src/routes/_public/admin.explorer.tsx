import { createFileRoute } from '@tanstack/react-router'
import { View } from '@/components/pages/admin/explorer/View'
import { pageTitle } from '@/lib/utils/page-title'

export const Route = createFileRoute('/_public/admin/explorer')({
  component: View,
  head: () => ({ meta: [{ title: pageTitle('Explorer · Admin') }] }),
})

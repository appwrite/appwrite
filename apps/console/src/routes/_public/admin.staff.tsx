import { createFileRoute } from '@tanstack/react-router'
import { View } from '@/components/pages/admin/staff/View'
import { pageTitle } from '@/lib/utils/page-title'

export const Route = createFileRoute('/_public/admin/staff')({
  component: View,
  head: () => ({ meta: [{ title: pageTitle('Staff · Admin') }] }),
})

import { createFileRoute } from '@tanstack/react-router'
import { View } from '@/components/pages/admin/payments/View'
import { pageTitle } from '@/lib/utils/page-title'

export const Route = createFileRoute('/_public/admin/payments')({
  component: View,
  head: () => ({ meta: [{ title: pageTitle('Payments · Admin') }] }),
})

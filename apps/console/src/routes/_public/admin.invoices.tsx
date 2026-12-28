import { createFileRoute } from '@tanstack/react-router'
import { View } from '@/components/pages/admin/invoices/View'
import { pageTitle } from '@/lib/utils/page-title'

export const Route = createFileRoute('/_public/admin/invoices')({
  component: View,
  head: () => ({ meta: [{ title: pageTitle('Invoices · Admin') }] }),
})

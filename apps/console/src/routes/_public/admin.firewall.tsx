import { createFileRoute } from '@tanstack/react-router'
import { View } from '@/components/pages/admin/firewall/View'
import { pageTitle } from '@/lib/utils/page-title'

export const Route = createFileRoute('/_public/admin/firewall')({
  component: View,
  head: () => ({ meta: [{ title: pageTitle('Firewall · Admin') }] }),
})

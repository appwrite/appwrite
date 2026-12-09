import { createFileRoute } from '@tanstack/react-router'
import { View } from '@/components/pages/admin/links/View'
import { pageTitle } from '@/lib/utils/page-title'

export const Route = createFileRoute('/_public/admin/links')({
  component: View,
  head: () => ({ meta: [{ title: pageTitle('Links · Admin') }] }),
})

import { createFileRoute } from '@tanstack/react-router'
import { View } from '@/components/pages/admin/cache/View'
import { pageTitle } from '@/lib/utils/page-title'

export const Route = createFileRoute('/_public/admin/cache')({
  component: View,
  head: () => ({ meta: [{ title: pageTitle('Cache · Admin') }] }),
})

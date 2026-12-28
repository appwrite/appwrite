import { createFileRoute } from '@tanstack/react-router'
import { View } from '@/components/pages/admin/credits/View'
import { pageTitle } from '@/lib/utils/page-title'

export const Route = createFileRoute('/_public/admin/credits')({
  component: View,
  head: () => ({ meta: [{ title: pageTitle('Credits · Admin') }] }),
})

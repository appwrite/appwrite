import { createFileRoute } from '@tanstack/react-router'
import { View } from '@/components/pages/admin/blocks/View'
import { pageTitle } from '@/lib/utils/page-title'

export const Route = createFileRoute('/_public/admin/blocks')({
  component: View,
  head: () => ({ meta: [{ title: pageTitle('Blocks · Admin') }] }),
})

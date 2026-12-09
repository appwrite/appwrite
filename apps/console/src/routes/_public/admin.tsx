import { createFileRoute } from '@tanstack/react-router'
import { AdminLayout } from '@/components/pages/admin/Layout'
import { adminSearchSchema } from '@/lib/admin/search'
import { pageTitle } from '@/lib/utils/page-title'

/**
 * Staff explorer for users, organizations and projects. Every page takes the
 * same search params, so a link can open any action prefilled.
 */
export const Route = createFileRoute('/_public/admin')({
  validateSearch: adminSearchSchema,
  component: AdminLayout,
  head: () => ({ meta: [{ title: pageTitle('Admin') }] }),
})

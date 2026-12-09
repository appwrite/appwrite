import { createFileRoute } from '@tanstack/react-router'
import { z } from 'zod'
import { RequireAuth } from '@/components/global/auth/RequireAuth'
import { BlocksApplyView } from '@/components/pages/blocks/apply/View'
import { pageTitle } from '@/lib/utils/page-title'

const blocksApplySearchSchema = z.object({
  projects: z.string().trim().min(1).optional(),
  org: z.string().trim().min(1).optional(),
  users: z.string().trim().min(1).optional(),
  reason: z.string().trim().min(1).optional(),
  ref: z.string().trim().min(1).optional(),
})

/**
 * `/blocks/apply?projects=<id>,<id>&org=<teamId>&users=<id|email>&reason=<text>&ref=<label>`:
 * the quick-action link the abuse report gives for each open abuser.
 * Nothing runs until an operator confirms on the page.
 */
export const Route = createFileRoute('/_public/blocks_/apply')({
  validateSearch: blocksApplySearchSchema,
  component: BlocksApplyPage,
  head: () => ({ meta: [{ title: pageTitle('Apply blocks') }] }),
})

function BlocksApplyPage() {
  const search = Route.useSearch()
  return (
    <RequireAuth>
      <BlocksApplyView search={search} />
    </RequireAuth>
  )
}

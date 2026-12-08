import { createFileRoute } from '@tanstack/react-router'
import { RequireAuth } from '@/components/global/auth/RequireAuth'
import { WafRulesConsoleView } from '@/components/pages/waf-rules/View'
import { pageTitle } from '@/lib/utils/page-title'

export const Route = createFileRoute('/_public/waf-rules')({
  component: WafRulesPage,
  head: () => ({ meta: [{ title: pageTitle('WAF rules') }] }),
})

function WafRulesPage() {
  return (
    <RequireAuth>
      <WafRulesConsoleView />
    </RequireAuth>
  )
}

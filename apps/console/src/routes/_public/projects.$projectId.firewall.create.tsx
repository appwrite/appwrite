import { createFileRoute } from '@tanstack/react-router'
import { lazy, Suspense } from 'react'
import {
  parseFirewallResourceIdSearch,
  parseFirewallResourceTypeSearch,
} from '@/lib/firewall/resource-selection'
import { pageTitle } from '@/lib/utils/page-title'

const FirewallCreateView = lazy(() =>
  import('@/components/pages/projects/$projectId/firewall/create/View').then(
    (m) => ({ default: m.View }),
  ),
)

function FirewallCreatePage() {
  return (
    <Suspense fallback={null}>
      <FirewallCreateView />
    </Suspense>
  )
}

function parseUsageFilterQuerySearch(value: unknown): string | undefined {
  if (typeof value !== 'string') return undefined
  const trimmed = value.trim()
  return trimmed.length > 0 ? trimmed : undefined
}

export const Route = createFileRoute(
  '/_public/projects/$projectId/firewall/create',
)({
  head: () => ({ meta: [{ title: pageTitle('Create firewall rule') }] }),
  validateSearch: (search: Record<string, unknown>) => {
    const resourceType = parseFirewallResourceTypeSearch(search.resourceType)
    const resourceId = parseFirewallResourceIdSearch(search.resourceId)
    const query = parseUsageFilterQuerySearch(search.query)
    return {
      ...(resourceType ? { resourceType } : {}),
      ...(resourceType &&
      resourceType !== 'api' &&
      resourceId
        ? { resourceId }
        : {}),
      ...(query ? { query } : {}),
    }
  },
  codeSplitGroupings: [],
  component: FirewallCreatePage,
})

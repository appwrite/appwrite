import { useIsFetching } from '@tanstack/react-query'
import { useAdminRefresh } from '@/lib/react-query/hooks/admin'
import { InvoicesTable } from '../_components/BillingTables'
import { SectionPane } from '../_components/EntityShell'
import { FilterSelect } from '../_components/Filters'
import { PaneToolbar } from '../_components/Pane'
import { EntitySelector } from '../_components/Selectors'
import { useAdminSearch } from '../_components/use-admin-search'

const INVOICE_STATUSES = [
  { value: 'pending', label: 'Pending' },
  { value: 'processing', label: 'Processing' },
  { value: 'succeeded', label: 'Succeeded' },
  { value: 'failed', label: 'Failed' },
  { value: 'cancelled', label: 'Cancelled' },
] as const

/** Invoices of every organization, newest first. */
export function View() {
  const { search, setSearch } = useAdminSearch()
  const refresh = useAdminRefresh()
  const fetching = useIsFetching({ queryKey: ['admin', 'invoices'] }) > 0

  return (
    <SectionPane
      title="Invoices"
      toolbar={
        <PaneToolbar onReload={() => void refresh()} isReloading={fetching}>
          <EntitySelector
            kind="organization"
            variant="filter"
            value={search.organizationId}
            onChange={(organization) => setSearch({ organizationId: organization?.id })}
          />
          <FilterSelect
            label="Status"
            value={search.status}
            onChange={(status) => setSearch({ status })}
            options={INVOICE_STATUSES}
          />
        </PaneToolbar>
      }
    >
      <InvoicesTable filters={{ teamId: search.organizationId, status: search.status }} />
    </SectionPane>
  )
}

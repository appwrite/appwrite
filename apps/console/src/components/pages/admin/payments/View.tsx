import { useIsFetching } from '@tanstack/react-query'
import { useAdminRefresh } from '@/lib/react-query/hooks/admin'
import { PaymentsTable } from '../_components/BillingTables'
import { SectionPane } from '../_components/EntityShell'
import { FilterSelect } from '../_components/Filters'
import { PaneToolbar } from '../_components/Pane'
import { EntitySelector, InvoiceSelector } from '../_components/Selectors'
import { useAdminSearch } from '../_components/use-admin-search'

/** Payment statuses, as Cloud's Payment model lists them. */
const PAYMENT_STATUSES = [
  { value: 'pending', label: 'Pending' },
  { value: 'processing', label: 'Processing' },
  { value: 'requires_authentication', label: 'Requires authentication' },
  { value: 'succeeded', label: 'Succeeded' },
  { value: 'failed', label: 'Failed' },
  { value: 'disputed', label: 'Disputed' },
  { value: 'partially_refunded', label: 'Partially refunded' },
  { value: 'refunded', label: 'Refunded' },
] as const

/** Payments of every organization, newest first. */
export function View() {
  const { search, setSearch } = useAdminSearch()
  const refresh = useAdminRefresh()
  const fetching = useIsFetching({ queryKey: ['admin', 'payments'] }) > 0

  return (
    <SectionPane
      title="Payments"
      toolbar={
        <PaneToolbar onReload={() => void refresh()} isReloading={fetching}>
          <EntitySelector
            kind="organization"
            variant="filter"
            value={search.organizationId}
            onChange={(organization) => setSearch({ organizationId: organization?.id })}
          />
          <InvoiceSelector
            organizationId={search.organizationId}
            value={search.invoice}
            onChange={(invoice) => setSearch({ invoice })}
          />
          <FilterSelect
            label="Status"
            value={search.status}
            onChange={(status) => setSearch({ status })}
            options={PAYMENT_STATUSES}
          />
        </PaneToolbar>
      }
    >
      <PaymentsTable
        filters={{
          teamId: search.organizationId,
          invoiceId: search.invoice,
          status: search.status,
        }}
      />
    </SectionPane>
  )
}

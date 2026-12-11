import { useIsFetching } from '@tanstack/react-query'
import { Button } from '@/components/ui/button'
import { CREDIT_STATUSES } from '@/lib/admin/labels'
import { useAdminRefresh } from '@/lib/react-query/hooks/admin'
import { CreditsTable } from '../_components/BillingTables'
import { SectionPane } from '../_components/EntityShell'
import { FilterSelect, IdFilter } from '../_components/Filters'
import { PANE_BUTTON_CLASSNAME, PaneToolbar } from '../_components/Pane'
import { useAdminSearch } from '../_components/use-admin-search'

/** Credits granted to every organization. */
export function View() {
  const { search, setSearch, openAction } = useAdminSearch()
  const refresh = useAdminRefresh()
  const fetching = useIsFetching({ queryKey: ['admin', 'credits'] }) > 0

  return (
    <SectionPane
      title="Credits"
      actions={
        <Button size="sm" className={PANE_BUTTON_CLASSNAME} onClick={() => openAction('credit')}>
          Grant credits
        </Button>
      }
      toolbar={
        <PaneToolbar onReload={() => void refresh()} isReloading={fetching}>
          <IdFilter
            value={search.organizationId}
            onChange={(organizationId) => setSearch({ organizationId })}
            placeholder="Organization ID"
          />
          <FilterSelect
            label="Status"
            value={search.status}
            onChange={(status) => setSearch({ status })}
            options={CREDIT_STATUSES}
          />
        </PaneToolbar>
      }
    >
      <CreditsTable filters={{ teamId: search.organizationId, status: search.status }} />
    </SectionPane>
  )
}

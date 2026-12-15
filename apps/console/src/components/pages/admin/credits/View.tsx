import { useIsFetching } from '@tanstack/react-query'
import { Button } from '@/components/ui/button'
import { CREDIT_STATUSES } from '@/lib/admin/labels'
import { useAdminRefresh } from '@/lib/react-query/hooks/admin'
import { CreditsTable } from '../_components/BillingTables'
import { SectionPane } from '../_components/EntityShell'
import { FilterSelect } from '../_components/Filters'
import { PANE_BUTTON_CLASSNAME, PaneToolbar } from '../_components/Pane'
import { EntitySelector } from '../_components/Selectors'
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
            options={CREDIT_STATUSES}
          />
        </PaneToolbar>
      }
    >
      <CreditsTable filters={{ teamId: search.organizationId, status: search.status }} />
    </SectionPane>
  )
}

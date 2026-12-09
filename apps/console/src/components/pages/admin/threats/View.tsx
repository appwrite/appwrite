import { useIsFetching } from '@tanstack/react-query'
import { Button } from '@/components/ui/button'
import { THREAT_RESOURCE_TYPES, THREAT_STATUSES } from '@/lib/admin/labels'
import { useAdminRefresh } from '@/lib/react-query/hooks/admin'
import { SectionPane } from '../_components/EntityShell'
import { FilterSelect, IdFilter } from '../_components/Filters'
import { PANE_BUTTON_CLASSNAME, PaneToolbar } from '../_components/Pane'
import { ThreatsTable } from '../_components/ThreatsTable'
import { useAdminSearch } from '../_components/use-admin-search'

/** The threat queue: open threats first, filterable by status, type and project. */
export function View() {
  const { search, setSearch, openAction } = useAdminSearch()
  const refresh = useAdminRefresh()
  const fetching = useIsFetching({ queryKey: ['admin', 'threats'] }) > 0
  // No status in the URL means the open queue; `all` shows every status.
  const status = search.status === 'all' ? undefined : (search.status ?? 'open')

  return (
    <SectionPane
      title="Threats"
      actions={
        <Button size="sm" className={PANE_BUTTON_CLASSNAME} onClick={() => openAction('threat', { projectId: search.project })}>
          Record threat
        </Button>
      }
      toolbar={
        <PaneToolbar onReload={() => void refresh()} isReloading={fetching}>
          <IdFilter
            value={search.project}
            onChange={(project) => setSearch({ project })}
            placeholder="Project ID"
          />
          <FilterSelect
            label="Status"
            value={status}
            onChange={(next) => setSearch({ status: next ?? 'all' })}
            options={THREAT_STATUSES}
          />
          <FilterSelect
            label="Type"
            value={search.type}
            onChange={(type) => setSearch({ type })}
            options={THREAT_RESOURCE_TYPES}
          />
        </PaneToolbar>
      }
    >
      <ThreatsTable
        filters={{
          status,
          resourceType: search.type,
          projectId: search.project,
        }}
      />
    </SectionPane>
  )
}

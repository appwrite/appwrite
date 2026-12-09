import { useIsFetching } from '@tanstack/react-query'
import { Button } from '@/components/ui/button'
import {
  THREAT_DETECTIONS,
  THREAT_RESOURCE_TYPES,
  THREAT_STATUSES,
} from '@/lib/admin/labels'
import { useAdminRefresh } from '@/lib/react-query/hooks/admin'
import { SectionPane } from '../_components/EntityShell'
import { FilterSelect, IdFilter, ResourceFilter } from '../_components/Filters'
import { PANE_BUTTON_CLASSNAME, PaneToolbar } from '../_components/Pane'
import { ThreatsTable } from '../_components/ThreatsTable'
import { useAdminSearch } from '../_components/use-admin-search'

/**
 * The threat queue: open threats first, filterable by project, resource,
 * status, resource type and how the threat was found. The API filters on
 * those fields only: findings (description, verdicts) cannot be searched.
 */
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
            className="w-[10rem]"
          />
          <ResourceFilter
            type={search.type}
            id={search.resource}
            types={THREAT_RESOURCE_TYPES}
            onChange={({ type, id }) => setSearch({ type, resource: id })}
          />
          <FilterSelect
            label="Status"
            value={status}
            onChange={(next) => setSearch({ status: next ?? 'all' })}
            options={THREAT_STATUSES}
          />
          <FilterSelect
            label="Detection"
            value={search.detection}
            onChange={(detection) => setSearch({ detection })}
            options={THREAT_DETECTIONS}
          />
        </PaneToolbar>
      }
    >
      <ThreatsTable
        filters={{
          status,
          resourceType: search.type,
          type: search.detection,
          projectId: search.project,
          resourceId: search.resource,
        }}
      />
    </SectionPane>
  )
}

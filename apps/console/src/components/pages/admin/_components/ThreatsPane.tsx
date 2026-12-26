import { useEffect, useState, type ReactNode } from 'react'
import { useIsFetching } from '@tanstack/react-query'
import {
  THREAT_DETECTIONS,
  THREAT_RESOURCE_TYPES,
  THREAT_STATUSES,
} from '@/lib/admin/labels'
import { useDebouncedValue } from '@/lib/hooks/useDebouncedValue'
import { useAdminRefresh } from '@/lib/react-query/hooks/admin'
import { SectionPane } from './EntityShell'
import { FilterSelect, ResourceFilter } from './Filters'
import { PaneSearch, PaneToolbar } from './Pane'
import { EntitySelector } from './Selectors'
import { ThreatCharts } from './ThreatCharts'
import { ThreatsTable } from './ThreatsTable'
import { useAdminSearch } from './use-admin-search'

/**
 * A threats list with its filters: words in what a detection found, project,
 * resource, status and how the threat was found. With no status in the URL
 * it lists open threats; `?status=all` lists every status. `scope` pins the
 * list to one organization or project, whose column and filter it hides.
 * `charts` adds how many came in, above the list.
 */
export function ThreatsPane({
  scope = {},
  actions,
  charts = false,
}: {
  scope?: { teamId?: string; projectId?: string }
  actions?: ReactNode
  charts?: boolean
}) {
  const { search, setSearch } = useAdminSearch()
  const [draft, setDraft] = useState(search.q ?? '')
  const debounced = useDebouncedValue(draft.trim(), 300)
  useEffect(() => {
    if ((search.q ?? '') !== debounced) setSearch({ q: debounced || undefined })
  }, [debounced, search.q, setSearch])
  const refresh = useAdminRefresh()
  const fetching = useIsFetching({ queryKey: ['admin', 'threats'] }) > 0
  const status = search.status === 'all' ? undefined : (search.status ?? 'open')
  const filters = {
    resourceType: search.type,
    type: search.detection,
    projectId: scope.projectId ?? search.project,
    teamId: scope.teamId,
    resourceId: search.resource,
    finding: search.q,
  }

  return (
    <SectionPane
      title="Threats"
      actions={actions}
      toolbar={
        <PaneToolbar onReload={() => void refresh()} isReloading={fetching}>
          <PaneSearch
            value={draft}
            onChange={setDraft}
            placeholder="Search findings"
            className="w-[14rem]"
          />
          {scope.projectId ? null : (
            <EntitySelector
              kind="project"
              variant="filter"
              organizationId={scope.teamId}
              value={search.project}
              onChange={(project) => setSearch({ project: project?.id, resource: undefined })}
            />
          )}
          {/* A project page names its organization; the Threats page's
              project filter is looked up from the project's threats. */}
          <ResourceFilter
            type={search.type}
            id={search.resource}
            types={THREAT_RESOURCE_TYPES}
            onChange={({ type, id }) => setSearch({ type, resource: id })}
            projectId={scope.projectId ?? search.project}
            organizationId={scope.projectId ? search.organizationId : scope.teamId}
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
      {charts ? <ThreatCharts filters={filters} /> : null}
      {/* The list fills what the charts leave; on a short screen it keeps
          room for a few rows and the pane scrolls. */}
      <div className="flex min-h-80 flex-1 flex-col">
        <ThreatsTable
          filters={{ status, ...filters }}
          hide={[
            ...(scope.projectId ? (['project'] as const) : []),
            ...(scope.teamId ? (['organization'] as const) : []),
          ]}
        />
      </div>
    </SectionPane>
  )
}

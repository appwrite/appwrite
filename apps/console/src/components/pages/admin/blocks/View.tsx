import { useIsFetching } from '@tanstack/react-query'
import { Button } from '@/components/ui/button'
import { BLOCK_RESOURCE_TYPES } from '@/lib/admin/labels'
import { useAdminRefresh } from '@/lib/react-query/hooks/admin'
import { BlocksTable } from '../_components/BlocksTable'
import { SectionPane } from '../_components/EntityShell'
import { FilterSelect } from '../_components/Filters'
import { PANE_BUTTON_CLASSNAME, PaneToolbar } from '../_components/Pane'
import { EntitySelector } from '../_components/Selectors'
import { useAdminSearch } from '../_components/use-admin-search'

/** Every resource block across regions. */
export function View() {
  const { search, setSearch, openAction } = useAdminSearch()
  const refresh = useAdminRefresh()
  const fetching = useIsFetching({ queryKey: ['admin', 'blocks'] }) > 0

  return (
    <SectionPane
      title="Blocks"
      actions={
        <Button
          size="sm"
          variant="destructive"
          className={PANE_BUTTON_CLASSNAME}
          onClick={() => openAction('block', { projectId: search.project })}
        >
          Block
        </Button>
      }
      toolbar={
        <PaneToolbar onReload={() => void refresh()} isReloading={fetching}>
          <EntitySelector
            kind="project"
            variant="filter"
            value={search.project}
            onChange={(project) => setSearch({ project: project?.id })}
          />
          <FilterSelect
            label="Type"
            value={search.type}
            onChange={(type) => setSearch({ type })}
            options={BLOCK_RESOURCE_TYPES}
          />
        </PaneToolbar>
      }
    >
      <BlocksTable
        filters={{ projectId: search.project, resourceType: search.type }}
      />
    </SectionPane>
  )
}

import { Button } from '@/components/ui/button'
import { PANE_BUTTON_CLASSNAME } from '../_components/Pane'
import { ThreatsPane } from '../_components/ThreatsPane'
import { useAdminSearch } from '../_components/use-admin-search'

/**
 * The threat queue: open threats first, searchable by what a detection found
 * and filterable by project, resource, status and how the threat was found.
 */
export function View() {
  const { search, openAction } = useAdminSearch()
  return (
    <ThreatsPane
      actions={
        <Button size="sm" className={PANE_BUTTON_CLASSNAME} onClick={() => openAction('threat', { projectId: search.project })}>
          Record threat
        </Button>
      }
    />
  )
}

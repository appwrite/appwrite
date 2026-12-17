import { Search } from 'lucide-react'
import { EmptyState } from '@/components/global/shared/EmptyState'
import { Button } from '@/components/ui/button'
import { focusAdminSearch } from '../_components/Rail'

/** Explorer with nothing open yet: the rail beside it does the finding. */
export function View() {
  return (
    <div className="flex h-full min-h-0 flex-1 items-center justify-center px-6">
      <EmptyState
        icon={Search}
        title="Find a user, an organization or a project"
        description="Search by name, email or ID in the explorer. Press / from anywhere in Admin to start."
        isEmpty
        action={
          <Button
            size="sm"
            variant="outline"
            className="h-8 text-[13px]"
            onClick={focusAdminSearch}
          >
            Search
          </Button>
        }
      />
    </div>
  )
}

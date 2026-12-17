import { Button } from '@/components/ui/button'
import { Panel } from '../_components/Cells'
import { SectionPane } from '../_components/EntityShell'
import { useAdminSearch } from '../_components/use-admin-search'

const SCOPES = [
  {
    scope: 'project',
    title: 'Project',
    description: "Everything a project caches, purged in the project's region.",
    label: 'Purge a project',
  },
  {
    scope: 'project-resource',
    title: 'Project resources',
    description: 'One resource type of a project, or one resource, such as a function or a bucket.',
    label: 'Purge project resources',
  },
  {
    scope: 'platform-resource',
    title: 'Platform resources',
    description: 'Platform records such as projects, organizations, users, rules or keys, in every region.',
    label: 'Purge platform resources',
  },
  {
    scope: 'platform',
    title: 'Whole platform',
    description: 'Every cached platform record in every region. Expect a short load spike while caches refill.',
    label: 'Purge platform cache',
  },
] as const

/** Cache purges, from the narrowest scope to the widest. */
export function View() {
  const { openAction } = useAdminSearch()
  return (
    <SectionPane title="Cache">
      <div className="grid gap-4 p-4 @3xl/admin:grid-cols-2">
        {SCOPES.map((item) => (
          <Panel key={item.scope} title={item.title} description={item.description}>
            <Button
              size="sm"
              variant={item.scope === 'platform' ? 'destructive' : 'outline'}
              className="h-9 text-[13px]"
              onClick={() => openAction('cache', { value: item.scope })}
            >
              {item.label}
            </Button>
          </Panel>
        ))}
      </div>
    </SectionPane>
  )
}

import { useQuery } from '@tanstack/react-query'
import { useNavigate } from '@tanstack/react-router'
import { ShieldAlert, ShieldBan, Wallet } from 'lucide-react'
import { CopyableId } from '@/components/global/shared/CopyableId'
import { RESOURCE_CARD_BASE_CLASSNAME, RESOURCE_CARD_INTERACTIVE_CLASSNAME } from '@/components/pages/projects/$projectId/shared/ResourceCard'
import { adminQueueCountQueryOptions } from '@/lib/react-query/hooks/admin'
import { cn } from '@/lib/utils'
import { Panel } from './_components/Cells'
import { SectionPane } from './_components/EntityShell'
import { ThreatsTable } from './_components/ThreatsTable'

const TILES = [
  { queue: 'threats', label: 'Open threats', to: '/admin/threats', filters: { status: 'open' }, icon: ShieldAlert },
  { queue: 'blocks', label: 'Blocks', to: '/admin/blocks', filters: {}, icon: ShieldBan },
  { queue: 'credits', label: 'Active credits', to: '/admin/credits', filters: { status: 'active' }, icon: Wallet },
] as const

/**
 * Links other systems can open. Each lands on the page with the action
 * prefilled; nothing runs until an operator confirms.
 */
const DEEP_LINKS = [
  { label: 'Block a function', path: '/admin/projects/<projectId>?action=block&resourceType=functions&resourceId=<functionId>&reason=<reason>' },
  { label: 'Block a project', path: '/admin/projects/<projectId>?action=block&reason=<reason>' },
  { label: 'Record a threat', path: '/admin/projects/<projectId>?action=threat&resourceType=sites&resourceId=<siteId>&description=<text>' },
  { label: 'Block a user', path: '/admin/users/<userId>?action=block&reason=<reason>' },
  { label: 'Block an organization', path: '/admin/organizations/<organizationId>?action=block&reason=<reason>' },
  { label: 'Grant credits', path: '/admin/organizations/<organizationId>?action=credit&amount=50&reason=<reason>' },
  { label: 'Change plan', path: '/admin/organizations/<organizationId>?action=plan&billingPlan=tier-1' },
  { label: 'Refund an invoice', path: '/admin/organizations/<organizationId>?action=refund&invoiceId=<invoiceId>' },
  { label: 'Open a threat', path: '/admin/threats?threatId=<threatId>' },
] as const

export function View() {
  const navigate = useNavigate()
  return (
    <SectionPane title="Overview">
      <div className="space-y-4 p-4">
        <div className="grid gap-3 @2xl/admin:grid-cols-3">
          {TILES.map((tile) => (
            <QueueTile
              key={tile.queue}
              {...tile}
              onOpen={() => void navigate({ to: tile.to })}
            />
          ))}
        </div>
        <section className="overflow-hidden rounded-xl border border-border bg-card/50">
          <div className="flex items-center justify-between gap-3 px-5 py-4">
            <h3 className="text-[15px] font-semibold text-foreground">Latest open threats</h3>
            <button
              type="button"
              className="link-neutral cursor-pointer text-[13px] hover:underline"
              onClick={() => void navigate({ to: '/admin/threats' })}
            >
              Open queue
            </button>
          </div>
          <div className="border-t border-border" />
          <ThreatsTable filters={{ status: 'open' }} />
        </section>
        <Panel
          title="Links from other systems"
          description="Any Admin page opens an action from its URL with the fields filled in. Nothing runs until an operator confirms. Every action dialog also has Copy link."
        >
          <ul className="space-y-2">
            {DEEP_LINKS.map((link) => (
              <li key={link.label} className="flex min-w-0 items-center justify-between gap-4">
                <span className="shrink-0 text-[13px] text-muted-foreground">{link.label}</span>
                <CopyableId id={link.path} size="sm" maxWidth={520} />
              </li>
            ))}
          </ul>
        </Panel>
      </div>
    </SectionPane>
  )
}

function QueueTile({
  queue,
  label,
  filters,
  icon: Icon,
  onOpen,
}: {
  queue: 'threats' | 'blocks' | 'credits'
  label: string
  filters: Record<string, string>
  icon: typeof ShieldAlert
  onOpen: () => void
}) {
  const count = useQuery(adminQueueCountQueryOptions(queue, filters))
  return (
    <button
      type="button"
      onClick={onOpen}
      className={cn(
        RESOURCE_CARD_BASE_CLASSNAME,
        RESOURCE_CARD_INTERACTIVE_CLASSNAME,
        'flex items-center gap-4 px-5 py-4 text-start',
      )}
    >
      <span className="flex h-9 w-9 shrink-0 items-center justify-center rounded-lg border border-border bg-background">
        <Icon className="h-4 w-4 text-foreground" />
      </span>
      <span className="min-w-0">
        <span className="block text-[13px] text-muted-foreground">{label}</span>
        <span className="block text-[22px] font-semibold tabular-nums text-foreground">
          {count.isError ? '—' : count.data === undefined ? '…' : count.data >= 5000 ? '5000+' : count.data}
        </span>
      </span>
    </button>
  )
}

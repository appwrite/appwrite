import { Info } from 'lucide-react'
import { CopyableId } from '@/components/global/shared/CopyableId'
import {
  Table,
  TableBody,
  TableCell,
  TableHead,
  TableHeader,
  TableRow,
} from '@/components/ui/table'
import { cn } from '@/lib/utils'
import { HEAD_CLASSNAME } from '../_components/AdminTable'
import { SectionPane } from '../_components/EntityShell'

/**
 * Links other systems (alerts, support tools, reports) can open. Each lands
 * on the page with the action prefilled; nothing runs until an operator
 * confirms.
 */
const GROUPS = [
  {
    label: 'Projects',
    links: [
      { label: 'Block a project', path: '/admin/projects/<projectId>?action=block&reason=<reason>' },
      { label: 'Block a function', path: '/admin/projects/<projectId>?action=block&resourceType=functions&resourceId=<functionId>&reason=<reason>' },
      { label: 'Record a threat', path: '/admin/projects/<projectId>?action=threat&resourceType=sites&resourceId=<siteId>&description=<text>' },
    ],
  },
  {
    label: 'Users',
    links: [
      { label: 'Block a user', path: '/admin/users/<userId>?action=block&reason=<reason>' },
      { label: 'Delete a leaked password and sign out', path: '/admin/users/<userId>?action=password&reason=<reason>' },
      { label: 'Delete several leaked passwords and sign out', path: '/admin/blocks?action=password&users=<userId>,<userId>&reason=<reason>' },
      { label: 'Sign out everywhere', path: '/admin/users/<userId>?action=sessions&reason=<reason>' },
    ],
  },
  {
    label: 'Organizations',
    links: [
      { label: 'Block an organization', path: '/admin/organizations/<organizationId>?action=block&reason=<reason>' },
      { label: 'Block organizations with their projects and accounts', path: '/admin/blocks?action=block&organizations=<organizationId>,<organizationId>&projects=<projectId>&users=<userId>&reason=<reason>' },
      { label: 'Grant credits', path: '/admin/organizations/<organizationId>?action=credit&amount=50&reason=<reason>' },
      { label: 'Change plan', path: '/admin/organizations/<organizationId>?action=plan&billingPlan=tier-1' },
      { label: 'Refund an invoice', path: '/admin/organizations/<organizationId>?action=refund&invoiceId=<invoiceId>' },
      { label: 'Cancel an unpaid invoice', path: '/admin/organizations/<organizationId>?action=cancel&invoiceId=<invoiceId>&reason=<reason>' },
    ],
  },
  {
    label: 'Firewall',
    links: [
      { label: 'Block email sign-ups from an address', path: '/admin/firewall?action=rule&rule=deny&name=<name>&description=<why>&conditions=[{"method":"equal","attribute":"ip","values":["<ip>"]},{"method":"equal","attribute":"method","values":["POST"]},{"method":"equal","attribute":"path","values":["/v1/account"]}]' },
      { label: 'Limit email sign-ins from an address', path: '/admin/firewall?action=rule&rule=rateLimit&name=<name>&description=<why>&conditions=[{"method":"equal","attribute":"ip","values":["<ip>"]},{"method":"equal","attribute":"path","values":["/v1/account/sessions/email"]}]&config={"limit":10,"interval":60}' },
      { label: 'Block an address from the whole Console', path: '/admin/firewall?action=rule&rule=deny&name=<name>&description=<why>&conditions=[{"method":"equal","attribute":"ip","values":["<ip>"]}]' },
    ],
  },
  {
    label: 'Queues',
    links: [
      { label: 'Open a threat', path: '/admin/threats?threatId=<threatId>' },
      { label: 'Failed payments', path: '/admin/payments?status=failed' },
    ],
  },
] as const

export function View() {
  return (
    <SectionPane title="Links">
      <div className="flex shrink-0 items-start gap-2.5 border-b border-border bg-muted/30 px-4 py-2.5 text-[12px] text-muted-foreground">
        <Info className="mt-px h-3.5 w-3.5 shrink-0" />
        <p>
          Any Admin page opens an action from its URL with the fields filled
          in, so alerts and support tools can link straight to it. Nothing runs
          until an operator confirms. Every action dialog also has Copy link.
          Firewall links fill in a deny or a rate limit only, and the form says
          which real customers the rule can stop.
        </p>
      </div>
      <Table withScrollContainer={false}>
        <TableHeader>
          <TableRow className="border-0 hover:bg-transparent">
            <TableHead className={cn(HEAD_CLASSNAME, 'w-56')}>Action</TableHead>
            <TableHead className={HEAD_CLASSNAME}>Link</TableHead>
          </TableRow>
        </TableHeader>
        <TableBody>
          {GROUPS.map((group) => (
            <GroupRows key={group.label} {...group} />
          ))}
        </TableBody>
      </Table>
    </SectionPane>
  )
}

function GroupRows({
  label,
  links,
}: {
  label: string
  links: readonly { label: string; path: string }[]
}) {
  return (
    <>
      <TableRow className="bg-muted/30 hover:bg-muted/30">
        <TableCell
          colSpan={2}
          className="px-4 py-2 text-[11px] font-semibold uppercase tracking-wider text-muted-foreground"
        >
          {label}
        </TableCell>
      </TableRow>
      {links.map((link) => (
        <TableRow key={link.label}>
          <TableCell className="px-4 py-3 text-[13px] text-foreground">
            {link.label}
          </TableCell>
          <TableCell className="px-4 py-3">
            <CopyableId id={link.path} size="sm" maxWidth={640} />
          </TableCell>
        </TableRow>
      ))}
    </>
  )
}

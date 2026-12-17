import { useState } from 'react'
import { useIsFetching, useMutation, useQuery } from '@tanstack/react-query'
import {
  Pencil,
  ShieldCheck,
  ToggleLeft,
  ToggleRight,
  Trash2,
} from 'lucide-react'
import { toast } from 'sonner'
import { ConfirmActionDialog } from '@/components/global/shared/ConfirmActionDialog'
import { Badge } from '@/components/ui/badge'
import { Button } from '@/components/ui/button'
import { Switch } from '@/components/ui/switch'
import { adminPreview } from '@/lib/appwrite/admin-preview'
import {
  FIREWALL_CREATABLE_ACTIONS,
  getFirewallActionBadgeClass,
  getFirewallActionLabel,
} from '@/lib/firewall/actions'
import {
  formatConditionSummary,
  parseFirewallConditions,
} from '@/lib/firewall/conditions'
import type { FirewallRule } from '@/lib/firewall/types'
import {
  adminWafRulesQueryOptions,
  useAdminRefresh,
  type AdminWafRuleFilters,
} from '@/lib/react-query/hooks/admin'
import { updateFirewallRule } from '@/lib/react-query/hooks/waf'
import { cn } from '@/lib/utils'
import { toastActionError } from '../actions/ActionDialog'
import {
  AdminTable,
  useAdminPaging,
  type AdminColumn,
} from '../_components/AdminTable'
import { Stacked, When } from '../_components/Cells'
import { SectionPane } from '../_components/EntityShell'
import { FilterSelect, IdFilter } from '../_components/Filters'
import { PANE_BUTTON_CLASSNAME, PaneToolbar } from '../_components/Pane'
import { useAdminSearch } from '../_components/use-admin-search'
import { RuleDrawer } from './RuleDrawer'

const ACTIONS = FIREWALL_CREATABLE_ACTIONS.map((action) => ({
  value: action,
  label: getFirewallActionLabel(action),
}))

const STATUSES = [
  { value: 'enabled', label: 'Enabled' },
  { value: 'disabled', label: 'Disabled' },
]

/**
 * The Console's own WAF rules: the firewall in front of the Console's API in
 * every region. A change is enforced everywhere on the next request.
 */
export function View() {
  const { search, setSearch } = useAdminSearch()
  const refresh = useAdminRefresh()
  const fetching = useIsFetching({ queryKey: ['admin', 'waf-rules'] }) > 0
  const [editing, setEditing] = useState<{ rule: FirewallRule | null } | null>(
    null,
  )

  const filters: AdminWafRuleFilters = {
    action: search.type,
    status: search.status,
    search: search.q,
  }

  return (
    <SectionPane
      title="Firewall"
      actions={
        <Button
          size="sm"
          className={PANE_BUTTON_CLASSNAME}
          onClick={() => setEditing({ rule: null })}
        >
          Create rule
        </Button>
      }
      toolbar={
        <PaneToolbar onReload={() => void refresh()} isReloading={fetching}>
          <IdFilter
            value={search.q}
            onChange={(q) => setSearch({ q })}
            placeholder="Search rules"
            className="w-[14rem]"
          />
          <FilterSelect
            label="Action"
            value={search.type}
            onChange={(type) => setSearch({ type })}
            options={ACTIONS}
          />
          <FilterSelect
            label="Status"
            value={search.status}
            onChange={(status) => setSearch({ status })}
            options={STATUSES}
          />
        </PaneToolbar>
      }
    >
      <RulesTable filters={filters} onEdit={(rule) => setEditing({ rule })} />
      <RuleDrawer
        open={!!editing}
        onOpenChange={(open) => !open && setEditing(null)}
        rule={editing?.rule ?? null}
      />
    </SectionPane>
  )
}

function RulesTable({
  filters,
  onEdit,
}: {
  filters: AdminWafRuleFilters
  onEdit: (rule: FirewallRule) => void
}) {
  const [paging, setPaging] = useAdminPaging(filters)
  const query = useQuery(adminWafRulesQueryOptions(filters, paging))
  const refresh = useAdminRefresh()
  const [deleting, setDeleting] = useState<FirewallRule | null>(null)

  const toggle = useMutation({
    mutationFn: (rule: FirewallRule) =>
      updateFirewallRule(adminPreview.waf(), {
        ruleId: rule.$id,
        action: rule.action,
        enabled: !rule.enabled,
      }),
    onSuccess: async (_data, rule) => {
      toast.success(rule.enabled ? 'Rule disabled' : 'Rule enabled')
      await refresh()
    },
    onError: toastActionError,
  })
  const remove = useMutation({
    mutationFn: (ruleId: string) => adminPreview.waf().deleteRule({ ruleId }),
    onSuccess: async () => {
      toast.success('Rule deleted')
      await refresh()
      setDeleting(null)
    },
    onError: toastActionError,
  })
  /** The rule whose switch is being flipped, shown in its new state. */
  const flipping = toggle.isPending ? toggle.variables : undefined

  const columns: AdminColumn<FirewallRule>[] = [
    {
      key: 'priority',
      header: 'Priority',
      className: 'w-[88px]',
      cell: (rule) => (
        <span className="font-mono text-[13px] tabular-nums">
          {rule.priority}
        </span>
      ),
    },
    {
      key: 'rule',
      header: 'Rule',
      cell: (rule) => (
        <Stacked
          primary={rule.name}
          secondary={rule.$id}
          className="max-w-[260px]"
        />
      ),
    },
    {
      key: 'action',
      header: 'Action',
      cell: (rule) => (
        <Badge
          variant="outline"
          className={cn(
            'text-[12px] font-medium',
            getFirewallActionBadgeClass(rule.action),
          )}
        >
          {getFirewallActionLabel(rule.action)}
        </Badge>
      ),
    },
    {
      key: 'conditions',
      header: 'Conditions',
      cell: (rule) => <ConditionsCell rule={rule} />,
    },
    {
      key: 'enabled',
      header: 'Enabled',
      cell: (rule) => (
        <Switch
          checked={flipping?.$id === rule.$id ? !rule.enabled : rule.enabled}
          disabled={toggle.isPending}
          onCheckedChange={() => toggle.mutate(rule)}
          onClick={(event) => event.stopPropagation()}
          aria-label={`${rule.enabled ? 'Disable' : 'Enable'} ${rule.name}`}
        />
      ),
    },
    {
      key: 'updated',
      header: 'Updated',
      cell: (rule) => <When date={rule.$updatedAt} />,
    },
  ]

  return (
    <>
      <AdminTable
        query={query}
        paging={paging}
        onPagingChange={setPaging}
        itemLabel="rules"
        emptyIcon={ShieldCheck}
        columns={columns}
        emptyTitle="No Console rules"
        emptyDescription="Rules you create here guard the Console's API in every region."
        onRowClick={onEdit}
        rowMenu={(rule) => ({
          noun: 'rule',
          actions: [
            { label: 'Update', icon: Pencil, onSelect: () => onEdit(rule) },
            {
              label: rule.enabled ? 'Disable' : 'Enable',
              icon: rule.enabled ? ToggleLeft : ToggleRight,
              disabled: toggle.isPending,
              onSelect: () => toggle.mutate(rule),
            },
          ],
          copy: { id: rule.$id, name: rule.name, json: () => rule },
          last: [
            {
              label: 'Delete',
              icon: Trash2,
              onSelect: () => setDeleting(rule),
            },
          ],
        })}
      />
      <ConfirmActionDialog
        open={!!deleting}
        onOpenChange={(open) => !open && setDeleting(null)}
        title="Delete rule"
        description={`"${deleting?.name ?? ''}" stops applying to the Console in every region. This can't be undone.`}
        confirmLabel="Delete rule"
        isConfirming={remove.isPending}
        onConfirm={() => deleting && remove.mutate(deleting.$id)}
      />
    </>
  )
}

/** The first conditions in one line each, and how many more there are. */
function ConditionsCell({ rule }: { rule: FirewallRule }) {
  const conditions = parseFirewallConditions(rule.conditions)
  if (conditions.length === 0) {
    return (
      <span className="text-[13px] text-muted-foreground">Every request</span>
    )
  }
  const summaries = conditions.map(formatConditionSummary)
  return (
    <div
      className="max-w-[360px] space-y-0.5 font-mono text-[12px] text-foreground/90"
      title={summaries.join('\n')}
    >
      {summaries.slice(0, 2).map((summary, index) => (
        <p key={index} className="truncate">
          {summary}
        </p>
      ))}
      {summaries.length > 2 ? (
        <p className="text-muted-foreground">+{summaries.length - 2} more</p>
      ) : null}
    </div>
  )
}

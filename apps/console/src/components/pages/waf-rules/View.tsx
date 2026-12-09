import { useEffect, useState } from 'react'
import { useNavigate } from '@tanstack/react-router'
import { Pencil, Plus, Trash2 } from 'lucide-react'
import { toast } from 'sonner'
import { useAuth } from '@/components/global/auth/RequireAuth'
import { ConsoleLayout } from '@/components/global/layout/ConsoleLayout'
import { CommandCenter } from '@/components/global/shared/CommandCenter'
import { ConfirmActionDialog } from '@/components/global/shared/ConfirmActionDialog'
import { MenuItemContent } from '@/components/global/shared/ContextMenuIcon'
import { RowActionsMenuTrigger } from '@/components/global/shared/RowActionsMenuTrigger'
import { RuleActionBadge } from '@/components/pages/projects/$projectId/firewall/_components/RuleActionBadge'
import { Button } from '@/components/ui/button'
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuSeparator,
  DropdownMenuTrigger,
} from '@/components/ui/dropdown-menu'
import { Switch } from '@/components/ui/switch'
import {
  Table,
  TableBody,
  TableCell,
  TableHead,
  TableHeader,
  TableRow,
} from '@/components/ui/table'
import { useKeyboardShortcut } from '@/hooks/use-keyboard-shortcuts'
import {
  formatConditionSummary,
  parseFirewallConditions,
} from '@/lib/firewall/conditions'
import type { FirewallRule } from '@/lib/firewall/types'
import { OPEN_COMMAND_CENTER_SHORTCUT_OPTIONS } from '@/lib/keyboard-shortcuts/use-global-command-shortcuts'
import { isOperatorAccount, type OperatorAccount } from '@/lib/operator-account'
import {
  useConsoleWafRules,
  useDeleteConsoleWafRule,
  usePendingConsoleWafRuleIds,
  useUpdateConsoleWafRule,
} from '@/lib/react-query/hooks/waf'
import { getErrorMessage } from '@/lib/utils/error-formatting'
import { RuleForm } from './RuleForm'

const HEAD_CLASS =
  'px-4 py-3 text-[12px] font-semibold text-muted-foreground uppercase tracking-wider'

function conditionsSummary(rule: FirewallRule): string {
  const parts = parseFirewallConditions(rule.conditions).map(
    formatConditionSummary,
  )
  return parts.length > 0 ? parts.join(' · ') : 'Matches every request'
}

export function WafRulesConsoleView() {
  const { account: rawAccount } = useAuth()
  const account = rawAccount as OperatorAccount | undefined
  const isOperator = isOperatorAccount(account)
  const navigate = useNavigate()
  const [commandCenterOpen, setCommandCenterOpen] = useState(false)
  const [formOpen, setFormOpen] = useState(false)
  const [editing, setEditing] = useState<FirewallRule | null>(null)
  const [deleting, setDeleting] = useState<FirewallRule | null>(null)

  useKeyboardShortcut(
    'meta+k',
    () => setCommandCenterOpen(true),
    OPEN_COMMAND_CENTER_SHORTCUT_OPTIONS,
  )
  useKeyboardShortcut(
    'control+k',
    () => setCommandCenterOpen(true),
    OPEN_COMMAND_CENTER_SHORTCUT_OPTIONS,
  )

  useEffect(() => {
    if (!account) return
    // Same gate as the Blocks and Cache pages. The API answers console WAF
    // requests from operators only; this only decides what to render.
    if (!isOperator) {
      navigate({ to: '/account', replace: true })
    }
  }, [account, isOperator, navigate])

  const { data, isLoading, error } = useConsoleWafRules({
    enabled: isOperator,
  })
  const updateMutation = useUpdateConsoleWafRule()
  const deleteMutation = useDeleteConsoleWafRule()
  const pendingRuleIds = usePendingConsoleWafRuleIds()
  const rules = data?.rules ?? []

  const handleToggle = async (rule: FirewallRule, enabled: boolean) => {
    try {
      await updateMutation.mutateAsync({
        ruleId: rule.$id,
        action: rule.action,
        enabled,
      })
      toast.success(enabled ? 'Rule enabled' : 'Rule disabled')
    } catch (err) {
      toast.error(getErrorMessage(err as Error, 'Failed to update rule'))
    }
  }

  const handleDelete = async () => {
    if (!deleting) return
    try {
      await deleteMutation.mutateAsync(deleting.$id)
      toast.success('Rule deleted')
      setDeleting(null)
    } catch (err) {
      toast.error(getErrorMessage(err as Error, 'Failed to delete rule'))
    }
  }

  const openCreate = () => {
    setEditing(null)
    setFormOpen(true)
  }

  const openEdit = (rule: FirewallRule) => {
    setEditing(rule)
    setFormOpen(true)
  }

  return (
    <>
      <ConsoleLayout
        header={{ onCommandCenterOpen: () => setCommandCenterOpen(true) }}
        showFooter
      >
        <div className="mx-auto flex w-full max-w-7xl items-center justify-between gap-3 px-4 py-4 sm:px-6">
          <div className="flex flex-col gap-1">
            <h1 className="text-[20px] font-semibold text-foreground">
              WAF rules
            </h1>
            <p className="text-[13px] text-muted-foreground">
              Firewall rules for the console itself. Lower priority numbers run
              first.
            </p>
            <p className="text-[13px] text-muted-foreground">
              These rules apply to every console user. Operators are not
              blocked by them, so a rule that is too broad can still be fixed
              here.
            </p>
          </div>
          <Button
            className="h-9 gap-2 text-[13px]"
            onClick={openCreate}
            disabled={!isOperator}
          >
            <Plus className="h-4 w-4" />
            Create rule
          </Button>
        </div>

        <div className="border-b border-border" />

        <div className="mx-auto w-full max-w-7xl px-4 py-6 sm:px-6">
          <div className="overflow-x-auto rounded-xl border border-border">
            <Table>
              <TableHeader>
                <TableRow className="hover:bg-transparent border-b border-border">
                  <TableHead className={`${HEAD_CLASS} w-[90px]`}>
                    Priority
                  </TableHead>
                  <TableHead className={HEAD_CLASS}>Name</TableHead>
                  <TableHead className={HEAD_CLASS}>Action</TableHead>
                  <TableHead className={HEAD_CLASS}>Conditions</TableHead>
                  <TableHead className={`${HEAD_CLASS} w-[90px]`}>
                    Enabled
                  </TableHead>
                  <TableHead className={`${HEAD_CLASS} text-right w-[60px]`} />
                </TableRow>
              </TableHeader>
              <TableBody>
                {isLoading ? (
                  <TableRow>
                    <TableCell
                      colSpan={6}
                      className="px-4 py-6 text-center text-[13px] text-muted-foreground"
                    >
                      Loading rules…
                    </TableCell>
                  </TableRow>
                ) : error ? (
                  <TableRow>
                    <TableCell
                      colSpan={6}
                      className="px-4 py-6 text-center text-[13px] text-destructive"
                    >
                      {getErrorMessage(
                        error as Error,
                        'Failed to load console WAF rules',
                      )}
                    </TableCell>
                  </TableRow>
                ) : rules.length === 0 ? (
                  <TableRow>
                    <TableCell
                      colSpan={6}
                      className="px-4 py-6 text-center text-[13px] text-muted-foreground"
                    >
                      No console WAF rules yet.
                    </TableCell>
                  </TableRow>
                ) : (
                  rules.map((rule) => {
                    const summary = conditionsSummary(rule)
                    return (
                      <TableRow key={rule.$id}>
                        <TableCell className="px-4 py-3 font-mono text-[13px] tabular-nums">
                          {rule.priority}
                        </TableCell>
                        <TableCell className="px-4 py-3">
                          <div className="flex min-w-0 flex-col">
                            <span className="text-[13px] font-medium text-foreground">
                              {rule.name}
                            </span>
                            <span className="font-mono text-[12px] text-muted-foreground">
                              {rule.$id}
                            </span>
                          </div>
                        </TableCell>
                        <TableCell className="px-4 py-3">
                          <RuleActionBadge action={rule.action} />
                        </TableCell>
                        <TableCell className="max-w-[420px] px-4 py-3">
                          <span
                            className="block truncate text-[13px] text-muted-foreground"
                            title={summary}
                          >
                            {summary}
                          </span>
                        </TableCell>
                        <TableCell className="px-4 py-3">
                          <Switch
                            checked={rule.enabled}
                            disabled={pendingRuleIds.has(rule.$id)}
                            onCheckedChange={(enabled) =>
                              handleToggle(rule, enabled)
                            }
                            aria-label={`Enabled: ${rule.name}`}
                          />
                        </TableCell>
                        <TableCell className="px-4 py-3 text-right">
                          <DropdownMenu>
                            <DropdownMenuTrigger asChild>
                              <RowActionsMenuTrigger
                                aria-label={`Actions for ${rule.name}`}
                              />
                            </DropdownMenuTrigger>
                            <DropdownMenuContent align="end" className="w-44">
                              <DropdownMenuItem onClick={() => openEdit(rule)}>
                                <MenuItemContent icon={Pencil}>
                                  Update
                                </MenuItemContent>
                              </DropdownMenuItem>
                              <DropdownMenuSeparator />
                              <DropdownMenuItem
                                onClick={() => setDeleting(rule)}
                              >
                                <MenuItemContent icon={Trash2}>
                                  Delete
                                </MenuItemContent>
                              </DropdownMenuItem>
                            </DropdownMenuContent>
                          </DropdownMenu>
                        </TableCell>
                      </TableRow>
                    )
                  })
                )}
              </TableBody>
            </Table>
          </div>
        </div>
      </ConsoleLayout>

      <RuleForm open={formOpen} onOpenChange={setFormOpen} rule={editing} />

      <ConfirmActionDialog
        open={!!deleting}
        onOpenChange={(open) => {
          if (!open) setDeleting(null)
        }}
        title="Delete console WAF rule"
        description={`Delete "${deleting?.name ?? ''}"? The console stops enforcing it at once. This action cannot be undone.`}
        confirmLabel="Delete"
        confirmVariant="destructive"
        onConfirm={handleDelete}
        isConfirming={deleteMutation.isPending}
      />

      <CommandCenter
        open={commandCenterOpen}
        onOpenChange={setCommandCenterOpen}
        context="account"
      />
    </>
  )
}

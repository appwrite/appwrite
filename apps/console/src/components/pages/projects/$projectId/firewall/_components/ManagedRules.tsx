import { useState } from 'react'
import { AlertCircle } from 'lucide-react'
import { toast } from 'sonner'
import { Badge } from '@/components/ui/badge'
import { Button } from '@/components/ui/button'
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogHeader,
  DialogTitle,
} from '@/components/ui/dialog'
import { Skeleton } from '@/components/ui/skeleton'
import { Switch } from '@/components/ui/switch'
import {
  Table,
  TableBody,
  TableCell,
  TableHead,
  TableHeader,
  TableRow,
} from '@/components/ui/table'
import {
  Tooltip,
  TooltipContent,
  TooltipProvider,
  TooltipTrigger,
} from '@/components/ui/tooltip'
import {
  useFirewallManagedRules,
  useUpdateFirewallManagedRule,
} from '@/lib/react-query/hooks'
import {
  managedRuleResourceTypeLabel,
  type FirewallManagedRule,
} from '@/lib/firewall/managed-rules'
import { getErrorMessage } from '@/lib/utils/error-formatting'
import { useT } from '@/lib/i18n/translate'
import { analyticsAttrs } from '@/lib/analytics-actions'
import { cn } from '@/lib/utils'

const HEAD_CLASS =
  'px-4 py-3 text-[12px] font-semibold text-muted-foreground uppercase tracking-wider'

interface ManagedRulesProps {
  projectId: string
  canWrite: boolean
  className?: string
}

/**
 * Rules Appwrite runs for every project, each with a project-wide switch.
 * Hidden when the API has no managed rules (or no endpoint for them yet).
 */
export function ManagedRules({
  projectId,
  canWrite,
  className,
}: ManagedRulesProps) {
  const t = useT()
  const { managedRules, isAvailable, isLoading, isRefetching, error, refetch } =
    useFirewallManagedRules(projectId)
  const updateMutation = useUpdateFirewallManagedRule(projectId)
  const [confirmingRule, setConfirmingRule] =
    useState<FirewallManagedRule | null>(null)
  const [pendingRuleId, setPendingRuleId] = useState<string | null>(null)

  const setEnabled = async (rule: FirewallManagedRule, enabled: boolean) => {
    setPendingRuleId(rule.$id)
    try {
      await updateMutation.mutateAsync({ ruleId: rule.$id, enabled })
      toast.success(
        enabled ? t('Managed rule turned on') : t('Managed rule turned off'),
      )
      setConfirmingRule(null)
    } catch (updateError) {
      toast.error(
        getErrorMessage(
          updateError as Error,
          t('Failed to update managed rule'),
        ),
      )
    } finally {
      setPendingRuleId(null)
    }
  }

  if (!isAvailable) return null
  if (!isLoading && !error && managedRules.length === 0) return null

  const noWritePermissionTooltip = t(
    "You don't have permission to update firewall rules.",
  )

  const renderRow = (rule: FirewallManagedRule) => {
    const isPending = pendingRuleId === rule.$id
    const statusSwitch = (
      <Switch
        checked={rule.enabled}
        disabled={!canWrite || isPending || updateMutation.isPending}
        onCheckedChange={(checked) => {
          if (checked) void setEnabled(rule, true)
          else setConfirmingRule(rule)
        }}
        aria-label={rule.enabled ? t('Disable rule') : t('Enable rule')}
        {...analyticsAttrs('firewall-managed-rule-toggle')}
      />
    )

    return (
      <TableRow key={rule.$id} data-testid="firewall-managed-rule">
        <TableCell className="px-4 py-3">
          {canWrite ? (
            statusSwitch
          ) : (
            <TooltipProvider delayDuration={0}>
              <Tooltip>
                <TooltipTrigger asChild>
                  <span className="inline-flex">{statusSwitch}</span>
                </TooltipTrigger>
                <TooltipContent side="top">
                  <p>{noWritePermissionTooltip}</p>
                </TooltipContent>
              </Tooltip>
            </TooltipProvider>
          )}
        </TableCell>
        <TableCell className="px-4 py-3 whitespace-normal">
          <div className="flex min-w-0 flex-col gap-0.5">
            <span className="text-[13px] font-medium text-foreground">
              {rule.name}
            </span>
            {rule.description ? (
              <span className="text-[12px] text-muted-foreground">
                {rule.description}
              </span>
            ) : null}
          </div>
        </TableCell>
        <TableCell className="px-4 py-3">
          <div className="flex flex-wrap gap-1">
            {rule.resourceTypes.length === 0 ? (
              <span className="text-[12px] text-muted-foreground">-</span>
            ) : (
              rule.resourceTypes.map((resourceType) => (
                <Badge
                  key={resourceType}
                  variant="info"
                  className="text-[10px] shrink-0"
                >
                  {t(managedRuleResourceTypeLabel(resourceType))}
                </Badge>
              ))
            )}
          </div>
        </TableCell>
      </TableRow>
    )
  }

  return (
    <section
      aria-labelledby="firewall-managed-rules-title"
      className={cn('space-y-3', className)}
      data-testid="firewall-managed-rules"
    >
      <div>
        <h2
          id="firewall-managed-rules-title"
          className="text-[15px] font-semibold text-foreground"
        >
          {t('Managed rules')}
        </h2>
        <p className="mt-1 text-[13px] text-muted-foreground">
          {t(
            "Appwrite maintains these rules and runs them for every project. They don't count toward your plan's rule limit or your Firewall usage.",
          )}
        </p>
      </div>

      <div className="rounded-xl border border-border bg-card/50 overflow-hidden">
        {error ? (
          <div className="flex flex-col items-center gap-3 px-6 py-8 text-center">
            <AlertCircle className="h-6 w-6 shrink-0 text-muted-foreground" />
            <div className="max-w-sm">
              <p className="text-[13px] font-medium text-foreground">
                {t("Couldn't load managed rules")}
              </p>
              <p className="mt-1 text-[12px] text-muted-foreground">
                {getErrorMessage(
                  error as Error,
                  t('Check your connection and try again.'),
                )}
              </p>
            </div>
            <Button
              variant="outline"
              size="sm"
              disabled={isRefetching}
              onClick={() => void refetch()}
            >
              {t('Try again')}
            </Button>
          </div>
        ) : (
          <Table>
            <TableHeader>
              <TableRow className="hover:bg-transparent border-b border-border">
                <TableHead className={`${HEAD_CLASS} w-[88px]`}>
                  {t('Status')}
                </TableHead>
                <TableHead className={HEAD_CLASS}>{t('Rule')}</TableHead>
                <TableHead className={`${HEAD_CLASS} w-[160px]`}>
                  {t('Applies to')}
                </TableHead>
              </TableRow>
            </TableHeader>
            <TableBody>
              {isLoading ? (
                <TableRow className="hover:bg-transparent">
                  <TableCell className="px-4 py-3">
                    <Skeleton className="h-5 w-8 rounded-full" />
                  </TableCell>
                  <TableCell className="px-4 py-3">
                    <div className="space-y-2">
                      <Skeleton className="h-4 w-48" />
                      <Skeleton className="h-3 w-80 max-w-full" />
                    </div>
                  </TableCell>
                  <TableCell className="px-4 py-3">
                    <Skeleton className="h-4 w-12" />
                  </TableCell>
                </TableRow>
              ) : (
                managedRules.map(renderRow)
              )}
            </TableBody>
          </Table>
        )}
      </div>

      <TurnOffManagedRule
        rule={confirmingRule}
        pending={!!confirmingRule && pendingRuleId === confirmingRule.$id}
        onOpenChange={(open) => {
          if (!open) setConfirmingRule(null)
        }}
        onConfirm={(rule) => void setEnabled(rule, false)}
      />
    </section>
  )
}

function TurnOffManagedRule({
  rule,
  pending,
  onOpenChange,
  onConfirm,
}: {
  rule: FirewallManagedRule | null
  pending: boolean
  onOpenChange: (open: boolean) => void
  onConfirm: (rule: FirewallManagedRule) => void
}) {
  const t = useT()

  return (
    <Dialog open={!!rule} onOpenChange={onOpenChange}>
      <DialogContent className="sm:max-w-md p-0">
        <DialogHeader className="px-6 pt-6 pb-4 text-left">
          <DialogTitle>{t('Turn off managed rule')}</DialogTitle>
          <DialogDescription asChild className="text-[13px] mt-2">
            <div className="space-y-2">
              {rule ? (
                <p>
                  <span className="font-medium text-foreground">
                    {rule.name}
                  </span>
                  {rule.description ? <>: {rule.description}</> : null}
                </p>
              ) : null}
              <p>
                {t(
                  'While it is off, the requests it blocks reach every resource it applies to in this project.',
                )}
              </p>
              <p>
                {t(
                  "To let only one path or one site through, keep this rule on and add a bypass rule in that site's Firewall tab instead.",
                )}
              </p>
            </div>
          </DialogDescription>
        </DialogHeader>
        <div className="px-6 py-4 border-t border-border bg-muted/30 flex flex-col-reverse gap-2 sm:flex-row sm:justify-end">
          <Button
            variant="outline"
            onClick={() => onOpenChange(false)}
            disabled={pending}
          >
            {t('Cancel')}
          </Button>
          <Button onClick={() => rule && onConfirm(rule)} disabled={pending}>
            {t('Turn off')}
          </Button>
        </div>
      </DialogContent>
    </Dialog>
  )
}

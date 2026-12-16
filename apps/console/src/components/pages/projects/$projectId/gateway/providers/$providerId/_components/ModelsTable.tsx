import { CopyableId } from '@/components/global/shared/CopyableId'
import { Badge } from '@/components/ui/badge'
import {
  Table,
  TableBody,
  TableCell,
  TableHead,
  TableHeader,
  TableRow,
} from '@/components/ui/table'
import { useConsoleProfile } from '@/hooks/use-console-profile'
import { formatGenerationCount } from '@/lib/ai/generations'
import type { AIDataPolicy } from '@/lib/appwrite/ai'
import type { GatewayModel } from '@/lib/appwrite/gateway'
import { getAIDataPolicyViolation, joinModel } from '@/lib/gateway/providers'
import { useT } from '@/lib/i18n/translate'
import { cn } from '@/lib/utils'
import { CreateGenerationButton } from '../../../_components/CreateGenerationButton'
import { DataTermsBadges } from '../../../_components/DataTermsBadges'

const HEAD_CLASS =
  'px-4 py-3 text-[12px] font-semibold uppercase tracking-wider text-muted-foreground'

type Policy = Pick<AIDataPolicy, 'retention' | 'regions' | 'training'>

/** A token limit, compact in the cell and exact on hover. `-` when the provider doesn't say. */
export function TokenLimit({ tokens }: { tokens?: number | null }) {
  if (tokens == null) return <span className="text-muted-foreground">-</span>
  return (
    <span title={tokens.toLocaleString()}>{formatGenerationCount(tokens)}</span>
  )
}

/** Whether the project's AI data policy lets a model be used. */
export function ModelAvailabilityBadge({
  model,
  policy,
}: {
  model: GatewayModel
  policy: Policy
}) {
  const t = useT()
  return getAIDataPolicyViolation(policy, model) !== null ? (
    <Badge variant="warning" className="text-[10px] shrink-0">
      {t('Blocked by data policy')}
    </Badge>
  ) : (
    <Badge variant="success" className="text-[10px] shrink-0">
      {t('Available')}
    </Badge>
  )
}

interface ModelsTableProps {
  projectId: string
  providerId: string
  /** One page of the provider's models, in the provider's order. */
  models: GatewayModel[]
  policy: Policy
  /** The policy is still being read: availability is not known yet. */
  isPolicyLoading?: boolean
  /** Whether the member may create generations. */
  canCreateGenerations?: boolean
  /**
   * Opens a model's details. Without it the table is a static preview: rows
   * open nothing and have no action.
   */
  onOpenModel?: (model: GatewayModel) => void
  className?: string
}

/** The text models a provider offers, with their limits and data terms. */
export function ModelsTable({
  projectId,
  providerId,
  models,
  policy,
  isPolicyLoading = false,
  canCreateGenerations = true,
  onOpenModel,
  className,
}: ModelsTableProps) {
  const t = useT()
  const { features } = useConsoleProfile()
  const interactive = !!onOpenModel
  // The row action links to the AI product: no column for it while it is off.
  const showAction = interactive && features.ai

  return (
    <div
      className={cn(
        'overflow-hidden rounded-lg border border-border bg-card',
        className,
      )}
    >
      <Table>
        <TableHeader>
          <TableRow className="border-b border-border hover:bg-transparent">
            <TableHead className={HEAD_CLASS}>{t('Model')}</TableHead>
            <TableHead className={cn(HEAD_CLASS, 'text-end')}>
              {t('Context')}
            </TableHead>
            <TableHead className={cn(HEAD_CLASS, 'text-end')}>
              {t('Max output')}
            </TableHead>
            <TableHead className={HEAD_CLASS}>{t('Parameters')}</TableHead>
            <TableHead className={HEAD_CLASS}>{t('Data terms')}</TableHead>
            <TableHead className={HEAD_CLASS}>{t('Availability')}</TableHead>
            {showAction ? (
              <TableHead className={cn(HEAD_CLASS, 'w-[180px] text-end')} />
            ) : null}
          </TableRow>
        </TableHeader>
        <TableBody>
          {models.map((model) => {
            const fullName = joinModel(providerId, model.$id)
            const blocked = getAIDataPolicyViolation(policy, model) !== null

            return (
              <TableRow
                key={model.$id}
                className={cn(
                  'border-b border-border/50 transition-colors',
                  interactive && 'cursor-pointer hover:bg-muted/30',
                )}
                onClick={(event) => {
                  if (!onOpenModel) return
                  const target = event.target as HTMLElement
                  if (target.closest('button') || target.closest('a')) return
                  onOpenModel(model)
                }}
              >
                <TableCell className="px-4 py-3">
                  <CopyableId
                    id={fullName}
                    size="xs"
                    maxWidth={320}
                    dir="ltr"
                  />
                </TableCell>
                <TableCell className="px-4 py-3 text-end font-mono text-[12px] text-foreground">
                  <TokenLimit tokens={model.contextTokens} />
                </TableCell>
                <TableCell className="px-4 py-3 text-end font-mono text-[12px] text-foreground">
                  <TokenLimit tokens={model.maxOutputTokens} />
                </TableCell>
                <TableCell className="px-4 py-3 text-[13px] text-muted-foreground">
                  {model.supportedParameters.length === 1
                    ? t('1 parameter supported')
                    : t('{count} parameters supported').replace(
                        '{count}',
                        String(model.supportedParameters.length),
                      )}
                </TableCell>
                <TableCell className="px-4 py-3">
                  <DataTermsBadges terms={model} />
                </TableCell>
                <TableCell className="px-4 py-3">
                  {isPolicyLoading ? (
                    <span className="text-[13px] text-muted-foreground">-</span>
                  ) : (
                    <ModelAvailabilityBadge model={model} policy={policy} />
                  )}
                </TableCell>
                {showAction ? (
                  <TableCell className="px-4 py-3 text-end">
                    <div
                      className="flex justify-end"
                      onClick={(event) => event.stopPropagation()}
                    >
                      <CreateGenerationButton
                        projectId={projectId}
                        prefill={{ model: fullName }}
                        disabledTooltip={
                          !canCreateGenerations
                            ? t(
                                "You don't have permission to create generations.",
                              )
                            : blocked && !isPolicyLoading
                              ? t(
                                  "The project's AI data policy blocks this model.",
                                )
                              : undefined
                        }
                        className="h-7 text-[12px]"
                      />
                    </div>
                  </TableCell>
                ) : null}
              </TableRow>
            )
          })}
        </TableBody>
      </Table>
    </div>
  )
}

import type { ReactNode } from 'react'
import { Cable, Copy, Info, StopCircle } from 'lucide-react'
import { BaseDrawer } from '@/components/global/shared/BaseDrawer'
import { ConnectCodeExample } from '@/components/global/shared/ConnectCodeExample'
import { CopyableId } from '@/components/global/shared/CopyableId'
import { Alert, AlertDescription } from '@/components/ui/alert'
import { Badge } from '@/components/ui/badge'
import { Button } from '@/components/ui/button'
import {
  Tooltip,
  TooltipContent,
  TooltipProvider,
  TooltipTrigger,
} from '@/components/ui/tooltip'
import { getIntlLocale } from '@/lib/i18n/date-format'
import { cn } from '@/lib/utils'
import { copyToClipboard } from '@/lib/utils/context-menu'
import type { MongoCurrentOp } from '@/lib/mongo/commands'
import { formatShell, numberValue } from '@/lib/mongo/ejson'
import {
  formatMongoDriver,
  formatMongoDuration,
  isLongRunningMongoOp,
  mongoClientOs,
  mongoClientPlatform,
  mongoCommandPreview,
  mongoConnectionLabel,
  mongoOperationName,
  mongoRunningSeconds,
} from '@/lib/mongo/metrics'
import { useT } from '@/lib/i18n/translate'
import { MongoConnectionStateBadge } from './MongoConnectionStateBadge'

type MongoConnectionDrawerProps = {
  open: boolean
  onOpenChange: (open: boolean) => void
  operation: MongoCurrentOp | null
  /** The connection closed after the drawer opened. */
  closed: boolean
  /** Why the operation can't be killed; unset when it can. */
  killDisabledReason?: string
  onKill: (operation: MongoCurrentOp) => void
  isKillPending: boolean
  onPointerDownOutside?: (event: Event & { target: EventTarget | null }) => void
}

function DetailSection({
  title,
  children,
  bodyClassName,
}: {
  title: string
  children: ReactNode
  bodyClassName?: string
}) {
  return (
    <section className="overflow-hidden rounded-xl border border-border bg-card/50">
      <div className="border-b border-border bg-muted/30 px-4 py-2.5">
        <h3 className="text-[11px] font-semibold uppercase tracking-wider text-muted-foreground">
          {title}
        </h3>
      </div>
      <div className={cn('px-4 py-3', bodyClassName)}>{children}</div>
    </section>
  )
}

function DetailField({
  label,
  children,
  className,
}: {
  label: string
  children: ReactNode
  className?: string
}) {
  return (
    <div className={cn('min-w-0', className)}>
      <p className="text-[10px] font-medium uppercase tracking-wider text-muted-foreground">
        {label}
      </p>
      <div className="mt-1">{children}</div>
    </div>
  )
}

function DetailText({
  value,
  mono = false,
}: {
  value: string | null
  mono?: boolean
}) {
  return (
    <p
      dir={mono ? 'ltr' : undefined}
      className={cn(
        'break-words',
        mono ? 'font-mono text-[12px]' : 'text-[13px]',
        value ? 'text-foreground' : 'text-muted-foreground',
      )}
    >
      {value ?? '-'}
    </p>
  )
}

export function MongoConnectionDrawer({
  open,
  onOpenChange,
  operation,
  closed,
  killDisabledReason,
  onKill,
  isKillPending,
  onPointerDownOutside,
}: MongoConnectionDrawerProps) {
  const t = useT()

  if (!operation) return null

  const label = mongoConnectionLabel(operation)
  const driver = formatMongoDriver(operation)
  const command = mongoCommandPreview(operation)
  const operationName = mongoOperationName(operation)
  const yields = numberValue(operation.raw.numYields)
  const killReason = closed
    ? t('This connection has closed.')
    : killDisabledReason

  const killButton = (
    <Button
      type="button"
      variant="outline"
      size="sm"
      className="h-9 text-[13px]"
      disabled={Boolean(killReason) || isKillPending}
      onClick={() => onKill(operation)}
    >
      <StopCircle className="me-1.5 h-3.5 w-3.5" />
      {t('Kill operation')}
    </Button>
  )

  return (
    <BaseDrawer
      open={open}
      onOpenChange={onOpenChange}
      title={t('Connection details')}
      description={t('Details for connection {connection}').replace(
        '{connection}',
        label,
      )}
      maxWidth="sm:max-w-xl"
      side="right"
      contentClassName="overflow-hidden"
      onPointerDownOutside={onPointerDownOutside}
      headerActions={
        <TooltipProvider delayDuration={0}>
          <Tooltip>
            <TooltipTrigger asChild>
              <Button
                type="button"
                variant="ghost"
                size="sm"
                className="h-8 w-8 shrink-0 p-0"
                onClick={() => void copyToClipboard(t('Connection ID'), label)}
              >
                <Copy className="h-4 w-4" />
                <span className="sr-only">{t('Copy connection ID')}</span>
              </Button>
            </TooltipTrigger>
            <TooltipContent side="bottom">
              {t('Copy connection ID')}
            </TooltipContent>
          </Tooltip>
        </TooltipProvider>
      }
    >
      <>
        <div className="shrink-0 border-t border-border" />
        <div className="flex min-h-0 flex-1 flex-col">
          <div className="min-h-0 flex-1 overflow-y-auto">
            <div className="space-y-5 px-6 py-6">
              <div className="rounded-xl border border-border bg-card/50 p-4">
                <div className="flex flex-wrap items-start gap-4">
                  <div className="flex h-12 w-12 shrink-0 items-center justify-center rounded-lg border border-border bg-muted/40 text-foreground">
                    <Cable className="h-5 w-5" />
                  </div>
                  <div className="min-w-0 flex-1">
                    <div className="flex flex-wrap items-center gap-2">
                      <span className="font-mono text-[16px] font-semibold tracking-tight text-foreground">
                        {label}
                      </span>
                      <MongoConnectionStateBadge operation={operation} />
                      {isLongRunningMongoOp(operation) ? (
                        <Badge
                          variant="warning"
                          className="shrink-0 text-[10px]"
                        >
                          {t('Long-running')}
                        </Badge>
                      ) : null}
                      {operation.internal ? (
                        <Badge
                          variant="outline"
                          className="shrink-0 text-[10px]"
                        >
                          {t('Console')}
                        </Badge>
                      ) : null}
                    </div>
                    <p className="mt-1.5 text-[13px] text-muted-foreground">
                      <span
                        className={cn(
                          operation.appName && 'font-medium text-foreground',
                        )}
                      >
                        {operation.appName ?? t('No app name')}
                      </span>
                      {driver ? (
                        <>
                          <span className="mx-1.5 text-border">·</span>
                          <span>{driver}</span>
                        </>
                      ) : null}
                    </p>
                    {operation.client ? (
                      <p className="mt-1 font-mono text-[12px] text-muted-foreground">
                        {operation.client}
                      </p>
                    ) : null}
                  </div>
                </div>
              </div>

              {closed ? (
                <Alert>
                  <Info className="h-4 w-4" />
                  <AlertDescription className="text-[13px]">
                    {t(
                      'This connection has closed. These are its last known details.',
                    )}
                  </AlertDescription>
                </Alert>
              ) : null}

              <DetailSection title={t('Connection')}>
                <div className="grid gap-4 sm:grid-cols-2">
                  <DetailField label={t('Connection ID')}>
                    <CopyableId id={label} size="xs" maxWidth={220} />
                  </DetailField>
                  <DetailField label={t('Client')}>
                    {operation.client ? (
                      <CopyableId
                        id={operation.client}
                        size="xs"
                        maxWidth={280}
                        className="max-w-full"
                      />
                    ) : (
                      <DetailText value={null} />
                    )}
                  </DetailField>
                  <DetailField label={t('App name')}>
                    <DetailText value={operation.appName} />
                  </DetailField>
                  <DetailField label={t('Driver')}>
                    <DetailText value={driver} />
                  </DetailField>
                  <DetailField label={t('Platform')}>
                    <DetailText value={mongoClientPlatform(operation)} />
                  </DetailField>
                  <DetailField label={t('Operating system')}>
                    <DetailText value={mongoClientOs(operation)} />
                  </DetailField>
                </div>
              </DetailSection>

              <DetailSection title={t('Operation')}>
                {operation.active ? (
                  <div className="grid gap-4 sm:grid-cols-2">
                    <DetailField label={t('Operation ID')}>
                      {operation.id ? (
                        <CopyableId
                          id={operation.id}
                          size="xs"
                          maxWidth={220}
                        />
                      ) : (
                        <DetailText value={null} />
                      )}
                    </DetailField>
                    <DetailField label={t('Operation')}>
                      <DetailText value={operationName} mono />
                    </DetailField>
                    <DetailField label={t('Namespace')}>
                      <DetailText value={operation.ns || null} mono />
                    </DetailField>
                    <DetailField label={t('Duration')}>
                      <DetailText
                        value={formatMongoDuration(
                          mongoRunningSeconds(operation),
                        )}
                      />
                    </DetailField>
                    <DetailField label={t('Query plan')}>
                      <DetailText value={operation.planSummary} mono />
                    </DetailField>
                    <DetailField label={t('Yields')}>
                      <DetailText
                        value={yields != null ? yields.toLocaleString(getIntlLocale()) : null}
                      />
                    </DetailField>
                  </div>
                ) : (
                  <p className="text-[13px] text-muted-foreground">
                    {t('No operation running on this connection.')}
                  </p>
                )}
              </DetailSection>

              {command ? (
                <DetailSection title={t('Command')} bodyClassName="p-0">
                  <ConnectCodeExample
                    code={formatShell(command)}
                    language="javascript"
                    headless
                    wrapLines
                  />
                </DetailSection>
              ) : null}
            </div>
          </div>

          <div className="flex shrink-0 flex-col-reverse gap-2 border-t border-border bg-muted/30 px-6 py-4 sm:flex-row sm:items-center sm:justify-end">
            {killReason ? (
              <TooltipProvider delayDuration={0}>
                <Tooltip>
                  <TooltipTrigger asChild>
                    <span className="inline-flex">{killButton}</span>
                  </TooltipTrigger>
                  <TooltipContent side="top" className="max-w-xs text-[12px]">
                    <p>{killReason}</p>
                  </TooltipContent>
                </Tooltip>
              </TooltipProvider>
            ) : (
              killButton
            )}
          </div>
        </div>
      </>
    </BaseDrawer>
  )
}

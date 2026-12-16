import { useState, type ReactNode } from 'react'
import { BaseDrawer } from '@/components/global/shared/BaseDrawer'
import { CodeBlock } from '@/components/global/shared/CodeBlock'
import { CopyableId } from '@/components/global/shared/CopyableId'
import { GatewayProviderIcon } from '@/components/global/shared/GatewayProviderIcon'
import { Badge } from '@/components/ui/badge'
import { useConsoleProfile } from '@/hooks/use-console-profile'
import type { AIDataPolicy } from '@/lib/appwrite/ai'
import type { GatewayModel, GatewayProvider } from '@/lib/appwrite/gateway'
import { getAIDataPolicyViolation, joinModel } from '@/lib/gateway/providers'
import { useT } from '@/lib/i18n/translate'
import { cn } from '@/lib/utils'
import { CreateGenerationButton } from '../../../_components/CreateGenerationButton'
import { DataTermsBadges } from '../../../_components/DataTermsBadges'
import { isAppwriteProvider } from '../../../_components/use-gateway-access'
import { ModelAvailabilityBadge } from './ModelsTable'

function DetailSection({
  title,
  children,
  bodyClassName,
}: {
  title: string
  children: ReactNode
  /** Overrides the body padding, e.g. `p-0` for a flush code block. */
  bodyClassName?: string
}) {
  return (
    <section className="overflow-hidden rounded-xl border border-border bg-card/40">
      <div className="border-b border-border bg-muted/20 px-4 py-2.5">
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
      <div className="mt-1 text-[13px] text-foreground">{children}</div>
    </div>
  )
}

/** A string as a single-quoted JavaScript literal. */
function quote(value: string): string {
  return `'${value.replace(/\\/g, '\\\\').replace(/'/g, "\\'")}'`
}

interface ModelDrawerProps {
  projectId: string
  provider: GatewayProvider
  /** The model to show. The drawer is open while one is set. */
  model: GatewayModel | null
  onOpenChange: (open: boolean) => void
  policy: Pick<AIDataPolicy, 'retention' | 'regions' | 'training'>
  /** The policy is still being read: availability is not known yet. */
  isPolicyLoading?: boolean
  /** Whether the member may create generations. */
  canCreateGenerations: boolean
}

/** Details of one model of a provider, and how to call it. */
export function ModelDrawer({
  projectId,
  provider,
  model,
  onOpenChange,
  policy,
  isPolicyLoading = false,
  canCreateGenerations,
}: ModelDrawerProps) {
  const t = useT()
  const { features } = useConsoleProfile()

  // The last model stays in the drawer while it slides out.
  const [shown, setShown] = useState(model)
  if (model && model !== shown) setShown(model)

  const fullName = shown ? joinModel(provider.$id, shown.$id) : ''
  const blocked =
    !!shown &&
    !isPolicyLoading &&
    getAIDataPolicyViolation(policy, shown) !== null
  const snippet = [
    'const generation = await ai.createTextGeneration({',
    `  model: ${quote(fullName)},`,
    "  messages: [{ role: 'user', content: 'Hello!' }],",
    '})',
  ].join('\n')

  const formatTokens = (tokens?: number | null) =>
    tokens == null
      ? '-'
      : t('{count} tokens').replace('{count}', tokens.toLocaleString())

  return (
    <BaseDrawer
      open={!!model}
      onOpenChange={onOpenChange}
      title={t('Model')}
      description={t('Details of the model and how to call it')}
      maxWidth="sm:max-w-xl"
      side="right"
    >
      {shown ? (
        <>
          <div className="shrink-0 border-t border-border" />
          <div className="flex min-h-0 flex-1 flex-col">
            <div className="flex-1 overflow-y-auto">
              <div className="space-y-5 px-6 py-6">
                <DetailSection title={t('Details')}>
                  <div className="grid gap-4 sm:grid-cols-2">
                    <DetailField label={t('Model')} className="sm:col-span-2">
                      <CopyableId
                        id={fullName}
                        size="xs"
                        constrainToContainer
                        dir="ltr"
                      />
                    </DetailField>
                    <DetailField label={t('Provider')}>
                      <span className="flex min-w-0 items-center gap-2">
                        <GatewayProviderIcon
                          type={provider.provider}
                          size="sm"
                        />
                        <span className="truncate">{provider.name}</span>
                      </span>
                    </DetailField>
                    <DetailField label={t('Availability')}>
                      {isPolicyLoading ? (
                        '-'
                      ) : (
                        <ModelAvailabilityBadge model={shown} policy={policy} />
                      )}
                    </DetailField>
                    <DetailField label={t('Context window')}>
                      {formatTokens(shown.contextTokens)}
                    </DetailField>
                    <DetailField label={t('Max output')}>
                      {formatTokens(shown.maxOutputTokens)}
                    </DetailField>
                    <DetailField
                      label={t('Data terms')}
                      className="sm:col-span-2"
                    >
                      <DataTermsBadges terms={shown} />
                    </DetailField>
                  </div>
                </DetailSection>

                <DetailSection title={t('Supported parameters')}>
                  <div className="flex flex-wrap gap-1.5">
                    {shown.supportedParameters.map((parameter) => (
                      <Badge
                        key={parameter}
                        variant="outline"
                        className="shrink-0 font-mono text-[11px]"
                      >
                        {parameter}
                      </Badge>
                    ))}
                  </div>
                  {isAppwriteProvider(provider.$id) ? null : (
                    <p className="mt-3 text-[12px] text-muted-foreground">
                      {t(
                        'For your own providers Appwrite only knows the two parameters every model takes. Others are passed on, and the provider decides.',
                      )}
                    </p>
                  )}
                </DetailSection>

                <DetailSection title={t('Example')} bodyClassName="p-0">
                  <CodeBlock
                    code={snippet}
                    language="node"
                    variant="headless"
                    copyInside
                  />
                </DetailSection>
              </div>
            </div>

            {features.ai ? (
              <div className="flex flex-shrink-0 items-center justify-start gap-2 border-t border-border bg-muted/30 px-6 py-4">
                <CreateGenerationButton
                  projectId={projectId}
                  prefill={{ model: fullName }}
                  variant="default"
                  showIcon={false}
                  className="h-9"
                  disabledTooltip={
                    !canCreateGenerations
                      ? t("You don't have permission to create generations.")
                      : blocked
                        ? t("The project's AI data policy blocks this model.")
                        : undefined
                  }
                />
              </div>
            ) : null}
          </div>
        </>
      ) : null}
    </BaseDrawer>
  )
}

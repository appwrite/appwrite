import { useEffect, useMemo, useState, type ReactNode } from 'react'
import { Link } from '@tanstack/react-router'
import type { Models } from '@appwrite.io/console'
import { Check, Copy, Plug2 } from 'lucide-react'
import { toast } from 'sonner'
import { BaseDrawer } from '@/components/global/shared/BaseDrawer'
import { ConnectCodeExample } from '@/components/global/shared/ConnectCodeExample'
import { CopyableId } from '@/components/global/shared/CopyableId'
import { AIProviderIcon } from '@/components/global/shared/AIProviderIcon'
import { Badge } from '@/components/ui/badge'
import { Button } from '@/components/ui/button'
import { useAnalytics } from '@/hooks/use-analytics'
import { getIntlLocale } from '@/lib/i18n/date-format'
import { ANALYTICS_ACTIONS } from '@/lib/analytics-actions'
import { buildAIConnectPrompt, getAISDKFiles } from '@/lib/ai/connect-snippets'
import { getModelGenerationType, getModelTypes } from '@/lib/ai/generations'
import { modelFilter } from '@/lib/ai/generation-links'
import { modelUsageFilter } from '@/lib/ai/usage-links'
import { getAIDataPolicyViolation, joinModel } from '@/lib/ai/providers'
import { getAITextGenerationSamples } from '@/lib/ai/sdk-snippets'
import { getApiEndpoint } from '@/lib/appwrite/endpoint'
import { useT } from '@/lib/i18n/translate'
import { useProject } from '@/lib/react-query/hooks'
import { cn } from '@/lib/utils'
import { ViewAIUsageButton } from '../../../../shared/ViewAIUsage'
import { ViewGenerationsButton } from '../../../../shared/ViewGenerations'
import { useProjectConnectDialog } from '../../../../shared/project-connect-dialog-context'
import { CreateGenerationButton } from '../../../_components/CreateGenerationButton'
import { DataTermsBadges } from '../../_components/DataTermsBadges'
import { isAppwriteProvider } from '../../../_components/use-ai-access'
import { ModelAvailabilityBadge, ModelTypeBadges } from './ModelsTable'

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

interface ModelDrawerProps {
  projectId: string
  provider: Models.AiProvider
  /** The model to show. The drawer is open while one is set. */
  model: Models.AiModel | null
  onOpenChange: (open: boolean) => void
  policy: Pick<Models.PolicyAiData, 'retention' | 'regions' | 'training'>
  /** The policy is still being read: availability is not known yet. */
  isPolicyLoading?: boolean
  /** Whether the member may create generations. */
  canCreateGenerations: boolean
}

/** The sample the drawer shows. Connect has the others. */
const SAMPLE_LANGUAGE = 'node'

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
  const { track } = useAnalytics()
  const projectConnect = useProjectConnectDialog()
  const { project } = useProject(projectId)
  const endpoint = useMemo(
    () => getApiEndpoint(project?.region),
    [project?.region],
  )
  // Streaming or not stays picked from one model to the next.
  const [fileIndex, setFileIndex] = useState(0)
  const [copiedPrompt, setCopiedPrompt] = useState(false)

  // The last model stays in the drawer while it slides out.
  const [shown, setShown] = useState(model)
  if (model && model !== shown) setShown(model)

  const fullName = shown ? joinModel(provider.$id, shown.$id) : ''
  // Limits, parameters and the samples are text's: a model that makes only
  // images, speech or videos has none of them.
  const makesText = !!shown && getModelTypes(shown).includes('text')
  const blocked =
    !!shown &&
    !isPolicyLoading &&
    getAIDataPolicyViolation(policy, shown) !== null
  const files = useMemo(() => {
    const samples = getAITextGenerationSamples({
      endpoint,
      projectId,
      model: fullName,
    })
    const sample =
      samples.find((item) => item.id === SAMPLE_LANGUAGE) ?? samples[0]
    return getAISDKFiles(sample)
  }, [endpoint, projectId, fullName])
  const file = files[fileIndex] ?? files[0]

  // The same prompt as the Connect dialog's AI tab, on the same sample.
  const handleCopyPrompt = async () => {
    try {
      await navigator.clipboard.writeText(
        buildAIConnectPrompt({
          projectId,
          projectName: project?.name,
          endpoint,
          entryId: 'appwrite',
          languageId: SAMPLE_LANGUAGE,
          model: fullName,
        }),
      )
      track(ANALYTICS_ACTIONS['copy-connect-ai-prompt'], { entry: 'appwrite' })
      setCopiedPrompt(true)
      toast.success(t('Prompt copied to clipboard'))
      setTimeout(() => setCopiedPrompt(false), 2000)
    } catch {
      toast.error(t('Failed to copy prompt'))
    }
  }

  // Connect opens instead of the drawer: it has drawers of its own, such as
  // the one that creates an API key, that open above a dialog and so can't
  // open above a drawer. Its AI tab shows this model.
  const openConnect = projectConnect
    ? () => {
        onOpenChange(false)
        projectConnect.openConnect('ai', { aiModel: fullName })
      }
    : null
  const prepareConnect = model ? projectConnect?.prepareConnect : undefined
  useEffect(() => {
    prepareConnect?.()
  }, [prepareConnect])

  const formatTokens = (tokens?: number | null) =>
    tokens == null
      ? '-'
      : t('{count} tokens').replace('{count}', tokens.toLocaleString(getIntlLocale()))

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
                    <DetailField label={t('Type')} className="sm:col-span-2">
                      <ModelTypeBadges model={shown} />
                    </DetailField>
                    <DetailField label={t('Provider')}>
                      <span className="flex min-w-0 items-center gap-2">
                        <AIProviderIcon type={provider.provider} size="sm" />
                        <span className="truncate">{provider.name}</span>
                      </span>
                    </DetailField>
                    <DetailField label={t('Availability')}>
                      {isPolicyLoading ? (
                        '-'
                      ) : (
                        <ModelAvailabilityBadge model={shown} policy={policy} />
                      )}
                      {blocked ? (
                        <Link
                          to="/projects/$projectId/ai/data-policy"
                          params={{ projectId }}
                          className="link-neutral mt-1.5 block w-fit text-[12px]"
                        >
                          {t('Open data policy')}
                        </Link>
                      ) : null}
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

                {makesText ? (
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
                ) : null}

                {makesText ? (
                  <DetailSection title={t('Example')} bodyClassName="p-0">
                    <ConnectCodeExample
                      code={file.code}
                      language={file.language}
                      tabs={files.map((item, index) => ({
                        id: String(index),
                        label: t(item.label),
                      }))}
                      activeTabId={String(fileIndex)}
                      onTabChange={(id) => setFileIndex(Number(id))}
                      selectorAriaLabel={t('Select file')}
                      headless
                    />
                    <div className="space-y-3 border-t border-border px-4 py-3">
                      <p className="text-[12px] text-muted-foreground">
                        {t(
                          'Node.js. Other languages and the setup are in Connect.',
                        )}
                      </p>
                      <div className="flex flex-wrap items-center gap-2">
                        {openConnect ? (
                          <Button
                            type="button"
                            size="sm"
                            className="h-8 gap-1.5 text-[12px]"
                            onClick={openConnect}
                          >
                            <Plug2 className="h-3.5 w-3.5" />
                            {t('Connect')}
                          </Button>
                        ) : null}
                        <Button
                          type="button"
                          variant="outline"
                          size="sm"
                          className="h-8 gap-1.5 text-[12px]"
                          data-analytics-track="manual"
                          onClick={() => void handleCopyPrompt()}
                        >
                          {copiedPrompt ? (
                            <Check className="h-3.5 w-3.5" />
                          ) : (
                            <Copy className="h-3.5 w-3.5" />
                          )}
                          {t('Copy prompt')}
                        </Button>
                      </div>
                    </div>
                  </DetailSection>
                ) : null}
              </div>
            </div>

            <div className="flex flex-shrink-0 items-center justify-start gap-2 border-t border-border bg-muted/30 px-6 py-4">
              <CreateGenerationButton
                projectId={projectId}
                prefill={{
                  model: fullName,
                  type: getModelGenerationType(shown),
                }}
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
              <ViewGenerationsButton
                projectId={projectId}
                filters={[modelFilter(fullName)]}
                className="h-9"
              />
              <ViewAIUsageButton
                projectId={projectId}
                filters={[modelUsageFilter(fullName)]}
                className="h-9"
              />
            </div>
          </div>
        </>
      ) : null}
    </BaseDrawer>
  )
}

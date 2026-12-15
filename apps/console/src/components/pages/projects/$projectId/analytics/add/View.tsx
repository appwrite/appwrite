import { useEffect, useMemo, useRef, useState } from 'react'
import { useNavigate } from '@tanstack/react-router'
import { AnalyticsPropertyType } from '@appwrite.io/console'
import {
  ArrowRight,
  BrainCircuit,
  Check,
  ChevronDown,
  Copy,
  ExternalLink,
} from 'lucide-react'
import { WizardLayout } from '@/components/global/shared/WizardLayout'
import { Badge } from '@/components/ui/badge'
import { Button } from '@/components/ui/button'
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuTrigger,
} from '@/components/ui/dropdown-menu'
import { Input } from '@/components/ui/input'
import { Label } from '@/components/ui/label'
import { IdInput } from '@/components/ui/id-input'
import { CopyableId } from '@/components/global/shared/CopyableId'
import { UpgradePlanLink } from '@/components/global/shared/UpgradePlanLink'
import { getErrorMessage } from '@/lib/utils/error-formatting'
import { useT } from '@/lib/i18n/translate'
import { getProjectApiEndpoint } from '@/lib/appwrite/sdk'
import {
  getAIChatIDEs,
  generateAIChatDeeplink,
  openAIChatDeeplink,
  type IDEConfig,
} from '@/lib/config/ide'
import {
  useAnalyticsFirstEvent,
  useAnalyticsProperty,
  useCreateAnalyticsProperty,
  useOrganizationScopes,
  useProject,
} from '@/lib/react-query/hooks'
import { useConsoleProfile } from '@/hooks/use-console-profile'
import { canCreateAnalyticsProperty } from '@/lib/console-access-checks'
import {
  ANALYTICS_PLATFORM_META,
  buildAnalyticsSetupPrompt,
  isAnalyticsPlatform,
  type AnalyticsPlatform,
} from '@/lib/analytics-wizard/snippets'
import { ANALYTICS_PROPERTY_TYPE_META } from '@/lib/analytics-wizard/property-types'
import { IntegrationSnippets } from '../_components/IntegrationSnippets'
import { useAnalyticsPropertiesPlanLimit } from '../_components/useAnalyticsPropertiesPlanLimit'
import { PlatformCards, TypeCards } from './_components/PlatformCards'
import { EventAside } from './_components/EventAside'

export type AddPropertySearchState = {
  step?: 'configure' | 'setup'
  type?: AnalyticsPropertyType
  platform?: AnalyticsPlatform
  propertyId?: string
  /** Legacy two-part configure step; ignored (configure is one page now). */
  configureStep?: 'platform' | 'details'
  /** Prefill values, e.g. from a site's "Add analytics". */
  name?: string
  domain?: string
}

type ViewProps = {
  projectId: string
  search: AddPropertySearchState
}

/**
 * Two stages, no progress bar:
 *
 * 1. Configure - name, type, domain, SDK and an optional custom ID on one page.
 * 2. Install - the snippet for the chosen platform while we wait for the
 *    first event. The user can skip at any point; tracking keeps working and
 *    the snippet is always available again in the property's settings.
 */
export function View({ projectId, search }: ViewProps) {
  const t = useT()
  const navigate = useNavigate()

  const step = search.step === 'setup' && search.propertyId ? 'setup' : 'configure'

  const { project } = useProject(projectId)
  const { features } = useConsoleProfile()
  const { access } = useOrganizationScopes(project?.teamId)
  const mayCreate = canCreateAnalyticsProperty(access, features)
  const planLimit = useAnalyticsPropertiesPlanLimit(projectId)
  // The setup step follows a create, which itself fills the last slot.
  const blockedByPlan =
    step === 'configure' && (planLimit.isAtLimit || planLimit.isChecking)

  const [name, setName] = useState(search.name ?? '')
  const [domain, setDomain] = useState(search.domain ?? '')
  const [propertyId, setPropertyId] = useState<string | undefined>(undefined)
  const [nameError, setNameError] = useState<string | null>(null)
  const [createError, setCreateError] = useState<string | null>(null)

  const createMutation = useCreateAnalyticsProperty(projectId)

  // The property created in stage 1 (or deep-linked via ?propertyId=).
  const { property } = useAnalyticsProperty(
    projectId,
    step === 'setup' ? search.propertyId : undefined,
  )

  // Only the setup step loads the property; there its saved type beats ?type=.
  const type = property?.type ?? search.type ?? AnalyticsPropertyType.Web
  const typePlatforms = ANALYTICS_PROPERTY_TYPE_META[type].platforms
  // A platform the type doesn't offer (stale or hand-edited URL) falls back
  // to the type's default SDK.
  const platform =
    isAnalyticsPlatform(search.platform) &&
    typePlatforms.includes(search.platform)
      ? search.platform
      : typePlatforms[0]

  const { eventReceived, firstEventName } = useAnalyticsFirstEvent(
    projectId,
    search.propertyId,
    step === 'setup',
  )

  useEffect(() => {
    if (!mayCreate) {
      navigate({
        to: '/projects/$projectId/analytics',
        params: { projectId },
        replace: true,
      })
    }
  }, [mayCreate, navigate, projectId])

  function updateSearch(patch: Partial<AddPropertySearchState>) {
    navigate({
      to: '/projects/$projectId/analytics/add',
      params: { projectId },
      // Prefill params are dropped: after the first render the form state
      // owns those values.
      search: {
        step: search.step,
        type: search.type,
        platform,
        propertyId: search.propertyId,
        ...patch,
      },
      replace: true,
    })
  }

  const openProperty = () => {
    if (!search.propertyId) return
    navigate({
      to: '/projects/$projectId/analytics/$propertyId',
      params: { projectId, propertyId: search.propertyId },
    })
  }

  const handleSubmit = (e: React.FormEvent) => {
    e.preventDefault()
    if (blockedByPlan) return
    setCreateError(null)

    if (!name.trim()) {
      setNameError(t('Name is required'))
      return
    }
    setNameError(null)

    createMutation.mutate(
      {
        propertyId,
        name: name.trim(),
        domain:
          type === AnalyticsPropertyType.Agent
            ? undefined
            : domain.trim() || undefined,
        type,
      },
      {
        onSuccess: (created) => {
          updateSearch({
            step: 'setup',
            propertyId: created.$id,
            type,
            platform,
          })
        },
        onError: (error) => setCreateError(getErrorMessage(error)),
      },
    )
  }

  const platformMeta = ANALYTICS_PLATFORM_META[platform]

  // "Set up with AI": the whole install for the selected platform, phrased
  // for a coding agent. Same prompt as the property's Install dialog.
  const promptText = useMemo(
    () =>
      property
        ? buildAnalyticsSetupPrompt(platform, {
            endpoint: getProjectApiEndpoint(projectId),
            projectId,
            trackingId: property.$id,
            domain: property.domain,
            propertyName: property.name,
          })
        : null,
    [platform, projectId, property],
  )

  // IDEs with an AI-chat deeplink, as in the Connect app wizard.
  const aiChatIDEs = useMemo(() => getAIChatIDEs(), [])
  const [copied, setCopied] = useState(false)
  const copiedTimeoutRef = useRef<ReturnType<typeof setTimeout> | null>(null)

  useEffect(
    () => () => {
      if (copiedTimeoutRef.current) clearTimeout(copiedTimeoutRef.current)
    },
    [],
  )

  const handleCopyPrompt = async () => {
    if (!promptText) return
    try {
      await navigator.clipboard.writeText(promptText)
      setCopied(true)
      if (copiedTimeoutRef.current) clearTimeout(copiedTimeoutRef.current)
      copiedTimeoutRef.current = setTimeout(() => setCopied(false), 2000)
    } catch {
      // Silent: the button keeps its "Copy prompt" icon, as in the app wizard.
    }
  }

  const handleOpenInIDE = (ide: IDEConfig) => {
    if (!promptText) return
    const deeplink = generateAIChatDeeplink(ide, promptText)
    if (deeplink) openAIChatDeeplink(deeplink)
  }

  return (
    <WizardLayout
      title={step === 'setup' ? t('Install tracking') : t('Create property')}
      fallbackPath={`/projects/${projectId}/analytics`}
      fullscreen
      // Single column: the layout defaults to a 2/3 + sidebar grid.
      useSidebar={false}
      constrainWidth
      maxWidth="max-w-3xl"
      footerAlign="right"
      footer={
        step === 'configure' ? (
          <Button
            key="wizard-create"
            type="submit"
            form="add-property-configure"
            disabled={createMutation.isPending || blockedByPlan}
          >
            {createMutation.isPending ? t('Creating...') : t('Create property')}
          </Button>
        ) : eventReceived ? (
          <Button key="wizard-open" type="button" onClick={openProperty}>
            {t('Open dashboard')}
            <ArrowRight className="ms-1.5 h-4 w-4 rtl:rotate-180" />
          </Button>
        ) : (
          // Tracking doesn't depend on this page: skipping is always safe.
          <Button
            key="wizard-skip"
            type="button"
            variant="outline"
            onClick={openProperty}
          >
            {t('Skip for now')}
          </Button>
        )
      }
    >
      {step === 'configure' ? (
        <form
          id="add-property-configure"
          onSubmit={handleSubmit}
          className="w-full space-y-8"
        >
          {blockedByPlan && planLimit.isAtLimit && (
            <p
              className="text-[13px] text-amber-600 dark:text-amber-400"
              data-testid="analytics-property-plan-limit"
            >
              {t('Your current plan includes up to')} {planLimit.limit}{' '}
              {planLimit.limit === 1
                ? t('analytics property')
                : t('analytics properties')}{' '}
              {t('per project.')} <UpgradePlanLink
                orgId={planLimit.orgId}
                analytics="analytics-property-limit-upgrade"
              />{' '}
              {t('to create another.')}
            </p>
          )}
          <section className="space-y-4">
            <div className="space-y-2">
              <Label htmlFor="add-property-name">
                {t('Name')} <span className="text-destructive">*</span>
              </Label>
              <Input
                id="add-property-name"
                type="text"
                placeholder={t('My website')}
                value={name}
                autoFocus
                onChange={(e) => {
                  setName(e.target.value)
                  if (nameError) setNameError(null)
                }}
                disabled={createMutation.isPending}
                className={nameError ? 'border-destructive' : ''}
              />
              {nameError && (
                <p className="text-[12px] text-destructive">{nameError}</p>
              )}
            </div>
          </section>

          <section className="space-y-3">
            <div>
              <Label>{t('Type')}</Label>
              <p className="mt-1 text-[12px] text-muted-foreground">
                {t(
                  'Decides which panels the dashboard shows. You can change it later in settings.',
                )}
              </p>
            </div>
            <TypeCards
              value={type}
              onChange={(next) =>
                updateSearch({
                  type: next,
                  platform: ANALYTICS_PROPERTY_TYPE_META[next].platforms[0],
                })
              }
              disabled={createMutation.isPending}
            />
          </section>

          {/* Agents have no domain to track. */}
          {type !== AnalyticsPropertyType.Agent ? (
            <div className="space-y-2">
              <Label htmlFor="add-property-domain">
                {t('Domain')}{' '}
                <span className="text-muted-foreground">({t('optional')})</span>
              </Label>
              <Input
                id="add-property-domain"
                type="text"
                placeholder={t('example.com')}
                value={domain}
                onChange={(e) => setDomain(e.target.value)}
                disabled={createMutation.isPending}
              />
              {type === AnalyticsPropertyType.Web ? (
                <p className="text-[12px] text-muted-foreground">
                  {t(
                    'The site you are tracking. Page paths in reports link to it.',
                  )}
                </p>
              ) : null}
            </div>
          ) : null}

          {typePlatforms.length > 1 ? (
            <section className="space-y-3">
              <div>
                <Label>{t('SDK')}</Label>
                <p className="mt-1 text-[12px] text-muted-foreground">
                  {t(
                    'Decides which install snippet you get next. You can switch any time.',
                  )}
                </p>
              </div>
              <PlatformCards
                platforms={typePlatforms}
                value={platform}
                onChange={(next) => updateSearch({ platform: next })}
                disabled={createMutation.isPending}
              />
            </section>
          ) : null}

          {/* Same pattern as the other create forms: label + collapsed ID chip. */}
          <div className="space-y-2">
            <Label htmlFor="add-property-id">{t('Property ID')}</Label>
            <IdInput
              id="add-property-id"
              value={propertyId}
              onChange={setPropertyId}
              maxLength={36}
              disabled={createMutation.isPending}
              placeholder={t('Leave blank to auto-generate')}
            />
          </div>

          <p className="border-t border-border pt-4 text-[12px] text-muted-foreground">
            {t(
              'Daily totals are bucketed in UTC. You can change every value later in settings.',
            )}
          </p>

          {createError && (
            <p className="text-[12px] text-destructive">{createError}</p>
          )}
        </form>
      ) : (
        <div className="w-full space-y-6">
          {/* Live status: waits for the first event, turns green when it lands. */}
          <EventAside
            platformSlug={platformMeta.iconSlug}
            eventReceived={eventReceived}
            firstEventName={firstEventName}
          />

          {/* Fastest path: hand the whole setup to a coding agent. */}
          <div className="overflow-hidden rounded-xl border border-border bg-card/50">
            <div className="px-5 py-4">
              <div className="flex flex-wrap items-center gap-2">
                <h3 className="text-[14px] font-semibold text-foreground">
                  {t('Set up with AI')}
                </h3>
                <Badge variant="success" className="text-[10px]">
                  {t('Recommended')}
                </Badge>
              </div>
              <p className="mt-0.5 text-[12px] text-muted-foreground">
                {t(
                  'Hand off a ready-made prompt with your endpoint and project ID to your favourite AI tool, or copy it anywhere.',
                )}
              </p>
            </div>
            <div className="flex flex-wrap gap-2 border-t border-border px-5 py-4">
              <Button
                type="button"
                size="sm"
                className="h-9 gap-1.5 text-[13px]"
                disabled={!promptText}
                onClick={() => void handleCopyPrompt()}
              >
                {copied ? <Check /> : <Copy />}
                {t('Copy prompt')}
              </Button>
              <DropdownMenu>
                <DropdownMenuTrigger asChild>
                  <Button
                    type="button"
                    variant="outline"
                    size="sm"
                    className="h-9 gap-1.5 text-[13px]"
                    disabled={!promptText}
                  >
                    <BrainCircuit />
                    {t('Open in tool')}
                    <ChevronDown />
                  </Button>
                </DropdownMenuTrigger>
                <DropdownMenuContent
                  align="start"
                  className="z-[10050] min-w-[200px]"
                >
                  {aiChatIDEs.map((ide) => (
                    <DropdownMenuItem
                      key={ide.id}
                      onClick={() => handleOpenInIDE(ide)}
                    >
                      <img
                        src={ide.iconPath}
                        alt={ide.name}
                        className="h-4 w-4"
                      />
                      <span className="ms-2">
                        {t('Prompt')} {ide.name}
                      </span>
                      <ExternalLink
                        className="ms-auto h-2.5 w-2.5 shrink-0 text-muted-foreground/30"
                        strokeWidth={1.25}
                      />
                    </DropdownMenuItem>
                  ))}
                </DropdownMenuContent>
              </DropdownMenu>
            </div>
          </div>

          <div className="overflow-hidden rounded-xl border border-border bg-card/50">
            <div className="flex flex-wrap items-center justify-between gap-3 px-5 py-4">
              <div className="min-w-0">
                <h3 className="truncate text-[14px] font-semibold text-foreground">
                  {property?.name ?? t('Loading property...')}
                </h3>
                <p className="mt-0.5 text-[12px] text-muted-foreground">
                  {t('Add this to your app, then open it so the first event reaches Appwrite.')}
                </p>
              </div>
              {property ? (
                <div className="flex flex-wrap items-center gap-x-4 gap-y-1">
                  <span className="inline-flex items-center gap-2 text-[12px] text-muted-foreground">
                    {t('Property ID')}
                    <CopyableId id={property.$id} size="xs" />
                  </span>
                </div>
              ) : null}
            </div>
            {property ? (
              <div className="border-t border-border px-5 py-5">
                <IntegrationSnippets
                  projectId={projectId}
                  property={property}
                  platforms={typePlatforms}
                  platform={platform}
                  onPlatformChange={(next) => updateSearch({ platform: next })}
                />
              </div>
            ) : null}
          </div>
        </div>
      )}
    </WizardLayout>
  )
}

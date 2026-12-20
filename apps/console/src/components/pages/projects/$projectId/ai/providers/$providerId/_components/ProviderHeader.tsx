import { useMemo, useState, type ComponentProps } from 'react'
import { Link, useNavigate } from '@tanstack/react-router'
import { ArrowLeft, ChevronDown } from 'lucide-react'
import type { Models } from '@appwrite.io/console'
import { CopyableId } from '@/components/global/shared/CopyableId'
import { AIProviderIcon } from '@/components/global/shared/AIProviderIcon'
import { Button } from '@/components/ui/button'
import {
  Command,
  CommandEmpty,
  CommandGroup,
  CommandInput,
  CommandItem,
  CommandList,
} from '@/components/ui/command'
import {
  Popover,
  PopoverContent,
  PopoverTrigger,
} from '@/components/ui/popover'
import { providerFilter } from '@/lib/ai/generation-links'
import { providerUsageFilter } from '@/lib/ai/usage-links'
import { useT } from '@/lib/i18n/translate'
import { useAIProviders } from '@/lib/react-query/hooks'
import { cn } from '@/lib/utils'
import { ServiceHeader, type Tab } from '../../../../shared/ServiceHeader'
import { ViewAIUsageButton } from '../../../../shared/ViewAIUsage'
import { ViewGenerationsButton } from '../../../../shared/ViewGenerations'
import { CreateGenerationButton } from '../../../_components/CreateGenerationButton'
import { ProviderStatusBadge } from '../../_components/ProviderStatusBadge'
import { getProviderUpdateType } from '../../../_components/use-ai-access'

export type ProviderTabId = 'models' | 'settings'

/** Back to the providers list, as every detail page's title starts. */
export function ProviderBackButton({ projectId }: { projectId: string }) {
  const t = useT()
  return (
    <Button
      variant="ghost"
      size="sm"
      asChild
      className="h-7 w-7 p-0"
      aria-label={t('Back to providers')}
    >
      <Link to="/projects/$projectId/ai/providers" params={{ projectId }}>
        <ArrowLeft className="h-4 w-4" />
      </Link>
    </Button>
  )
}

/**
 * The provider's name, as a switcher to the project's other providers. The
 * shared title switcher searches fixed kinds of resources, and a provider is
 * not one of them, so this one lists the providers itself.
 */
function ProviderTitleSwitcher({
  projectId,
  provider,
  activeTab,
}: {
  projectId: string
  provider: Models.AiProvider
  activeTab: ProviderTabId
}) {
  const t = useT()
  const navigate = useNavigate()
  const [open, setOpen] = useState(false)
  const { providers } = useAIProviders(projectId)

  if (providers.length < 2) {
    return <span className="truncate">{provider.name}</span>
  }

  return (
    <Popover open={open} onOpenChange={setOpen}>
      <PopoverTrigger asChild>
        <button
          type="button"
          className={cn(
            'inline-flex min-w-0 max-w-full items-center gap-1 rounded-md px-1 py-0.5 text-start text-[17px] font-semibold text-foreground transition-colors',
            'hover:bg-accent/60 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring',
          )}
          aria-label={t('Switch provider')}
        >
          <span className="truncate">{provider.name}</span>
          <ChevronDown className="h-3.5 w-3.5 shrink-0 opacity-50" />
        </button>
      </PopoverTrigger>
      <PopoverContent
        className="w-[min(100vw-2rem,320px)] p-0"
        align="start"
        onWheelCapture={(event) => event.stopPropagation()}
      >
        <Command>
          <CommandInput
            placeholder={t('Search providers by name or ID...')}
            className="h-9"
          />
          <CommandList className="max-h-[240px] overflow-y-auto overscroll-contain">
            <CommandEmpty>{t('No results found')}</CommandEmpty>
            <CommandGroup>
              {providers.map((item) => (
                <CommandItem
                  key={item.$id}
                  value={`${item.$id} ${item.name}`}
                  onSelect={() => {
                    setOpen(false)
                    if (item.$id === provider.$id) return
                    // `appwrite` is read-only: it has no settings to land on.
                    const keepSettings =
                      activeTab === 'settings' &&
                      getProviderUpdateType(item) !== null
                    void navigate({
                      to: keepSettings
                        ? '/projects/$projectId/ai/providers/$providerId/settings'
                        : '/projects/$projectId/ai/providers/$providerId',
                      params: { projectId, providerId: item.$id },
                    })
                  }}
                  className={cn(
                    'gap-2',
                    item.$id === provider.$id && 'bg-accent/50',
                  )}
                >
                  <AIProviderIcon type={item.provider} size="sm" />
                  <span className="truncate">{item.name}</span>
                </CommandItem>
              ))}
            </CommandGroup>
          </CommandList>
        </Command>
      </PopoverContent>
    </Popover>
  )
}

type ProviderHeaderProps = Omit<
  ComponentProps<typeof ServiceHeader>,
  'title' | 'tabs' | 'activeTab' | 'titleRightContent' | 'fullWidthBorder'
> & {
  projectId: string
  provider: Models.AiProvider
  activeTab: ProviderTabId
  /** Whether the member may create generations. */
  canCreateGenerations: boolean
}

/**
 * Header of a provider's page, the same on both of its tabs: back, the
 * provider's logo, name, ID and status, and the links to its generations and to
 * create one with it. Each tab adds its own toolbar through the `ServiceHeader` props.
 */
export function ProviderHeader({
  projectId,
  provider,
  activeTab,
  canCreateGenerations,
  ...props
}: ProviderHeaderProps) {
  const t = useT()
  // `appwrite` is the same in every project: nothing of it can be set.
  const readOnly = getProviderUpdateType(provider) === null

  const tabs: Tab[] = useMemo(() => {
    const params = { projectId, providerId: provider.$id }
    return [
      {
        id: 'models',
        label: t('Models'),
        to: '/projects/$projectId/ai/providers/$providerId',
        params,
      },
      ...(readOnly
        ? []
        : [
            {
              id: 'settings',
              label: t('Settings'),
              to: '/projects/$projectId/ai/providers/$providerId/settings',
              params,
            },
          ]),
    ]
  }, [projectId, provider.$id, readOnly, t])

  const createGenerationTooltip = !canCreateGenerations
    ? t("You don't have permission to create generations.")
    : !provider.enabled
      ? t('Enable this provider to create generations with it.')
      : undefined

  return (
    <ServiceHeader
      title={
        <div className="flex min-w-0 items-center gap-2">
          <ProviderBackButton projectId={projectId} />
          <AIProviderIcon type={provider.provider} size="md" />
          <ProviderTitleSwitcher
            projectId={projectId}
            provider={provider}
            activeTab={activeTab}
          />
          <CopyableId id={provider.$id} size="xs" className="shrink-0" />
          <ProviderStatusBadge provider={provider} />
        </div>
      }
      titleRightContent={
        <>
          {/* A phone has no room for both next to the title. */}
          <ViewAIUsageButton
            projectId={projectId}
            filters={[providerUsageFilter(provider.$id)]}
            className="max-sm:hidden"
          />
          <ViewGenerationsButton
            projectId={projectId}
            filters={[providerFilter(provider.$id)]}
            className="max-sm:hidden"
          />
          <CreateGenerationButton
            projectId={projectId}
            prefill={{ provider: provider.$id }}
            disabledTooltip={createGenerationTooltip}
          />
        </>
      }
      tabs={tabs}
      activeTab={activeTab}
      fullWidthBorder
      {...props}
    />
  )
}

/** Header of a provider's page while there is no provider to show. */
export function ProviderHeaderPlaceholder({
  projectId,
  providerId,
}: {
  projectId: string
  providerId: string
}) {
  const t = useT()
  return (
    <ServiceHeader
      title={
        <div className="flex min-w-0 items-center gap-2">
          <ProviderBackButton projectId={projectId} />
          <span className="truncate">{t('Provider')}</span>
          <CopyableId id={providerId} size="xs" className="shrink-0" />
        </div>
      }
      fullWidthBorder
    />
  )
}

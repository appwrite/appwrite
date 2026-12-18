import { useMemo, type ComponentProps } from 'react'
import { Button } from '@/components/ui/button'
import type { AITab } from '@/lib/console-access-checks'
import { useT } from '@/lib/i18n/translate'
import { useProjectSupportsAI } from '../../shared/AIPlanGate'
import { useProjectConnectDialog } from '../../shared/ProjectConnectDialogContext'
import { ServiceHeader, type Tab } from '../../shared/ServiceHeader'
import { useAIAccess } from './use-ai-access'

export type AIServiceTabId = AITab

type AIServiceHeaderProps = Omit<
  ComponentProps<typeof ServiceHeader>,
  'title' | 'tabs' | 'activeTab' | 'titleRightContent' | 'fullWidthBorder'
> & {
  projectId: string
  activeTab: AIServiceTabId
}

/**
 * Header of the AI pages: the title, the tabs and the button that opens the
 * Connect dialog on its AI tab. Each page adds its own toolbar through the
 * `ServiceHeader` props.
 */
export function AIServiceHeader({
  projectId,
  activeTab,
  ...props
}: AIServiceHeaderProps) {
  const t = useT()
  const projectConnect = useProjectConnectDialog()
  const { supportsAI } = useProjectSupportsAI(projectId)
  // Each tab shows only to members with its read scope: it would fail for others.
  const { tabs: openTabs } = useAIAccess(projectId)

  const tabs = useMemo<Tab[]>(() => {
    const params = { projectId }
    const allTabs: (Tab & { id: AIServiceTabId })[] = [
      {
        id: 'overview',
        label: t('Overview'),
        to: '/projects/$projectId/ai',
        params,
      },
      {
        id: 'generations',
        label: t('Generations'),
        to: '/projects/$projectId/ai/generations',
        params,
      },
      {
        id: 'providers',
        label: t('Providers'),
        to: '/projects/$projectId/ai/providers',
        params,
      },
      {
        id: 'guardrails',
        label: t('Guardrails'),
        to: '/projects/$projectId/ai/guardrails',
        params,
      },
      {
        id: 'router',
        label: t('Router'),
        to: '/projects/$projectId/ai/router',
        params,
      },
      {
        id: 'data-policy',
        label: t('Data policy'),
        to: '/projects/$projectId/ai/data-policy',
        params,
      },
    ]
    return allTabs.filter((tab) => openTabs.includes(tab.id))
  }, [projectId, openTabs, t])

  return (
    <ServiceHeader
      title={t('AI')}
      tabs={tabs}
      activeTab={activeTab}
      fullWidthBorder
      titleRightContent={
        <Button
          type="button"
          variant="outline"
          size="sm"
          className="h-8 text-[13px]"
          disabled={!projectConnect || !supportsAI}
          onClick={() => projectConnect?.openConnect('ai')}
        >
          {t('Connect')}
        </Button>
      }
      {...props}
    />
  )
}

import { Link } from '@tanstack/react-router'
import { BarChart3 } from 'lucide-react'
import {
  MenuItemContent,
  menuItemRowClassName,
} from '@/components/global/shared/ContextMenuIcon'
import { Button } from '@/components/ui/button'
import { DropdownMenuItem } from '@/components/ui/dropdown-menu'
import { useConsoleProfile } from '@/hooks/use-console-profile'
import { getAIUsageLinkProps } from '@/lib/ai/usage-links'
import { canSeeUsageNav } from '@/lib/console-access-checks'
import { useT } from '@/lib/i18n/translate'
import { useOrganizationScopes, useProject } from '@/lib/react-query/hooks'
import type { CompactFilterKey } from '@/lib/table-filters'
import { cn } from '@/lib/utils'
import { useProjectSupportsAI } from './AIPlanGate'

/** The usage page is on, the member may open it, and the plan has AI. */
function useAIUsageAvailable(projectId: string) {
  const { features } = useConsoleProfile()
  const { project } = useProject(projectId)
  const { access } = useOrganizationScopes(project?.teamId)
  const { supportsAI } = useProjectSupportsAI(projectId)
  return features.usageStats && canSeeUsageNav(access, features) && supportsAI
}

interface ViewAIUsageProps {
  projectId: string
  /** What the AI usage page opens filtered by. */
  filters: CompactFilterKey[]
}

/** Link to the AI usage of a provider or a model. Nothing where usage can't be opened. */
export function ViewAIUsageButton({
  projectId,
  filters,
  className,
}: ViewAIUsageProps & { className?: string }) {
  const t = useT()
  if (!useAIUsageAvailable(projectId)) return null
  return (
    <Button
      variant="outline"
      size="sm"
      className={cn('h-8 text-[13px]', className)}
      asChild
    >
      <Link {...getAIUsageLinkProps(projectId, filters)}>
        {t('View usage')}
      </Link>
    </Button>
  )
}

/** The same link in a row's actions menu. */
export function ViewAIUsageMenuItem({ projectId, filters }: ViewAIUsageProps) {
  const t = useT()
  if (!useAIUsageAvailable(projectId)) return null
  return (
    <DropdownMenuItem asChild>
      <Link
        {...getAIUsageLinkProps(projectId, filters)}
        className={menuItemRowClassName}
      >
        <MenuItemContent icon={BarChart3}>{t('View usage')}</MenuItemContent>
      </Link>
    </DropdownMenuItem>
  )
}

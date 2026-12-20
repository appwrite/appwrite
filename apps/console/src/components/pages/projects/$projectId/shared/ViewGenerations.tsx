import { Link } from '@tanstack/react-router'
import { ScrollText } from 'lucide-react'
import {
  MenuItemContent,
  menuItemRowClassName,
} from '@/components/global/shared/ContextMenuIcon'
import { Button } from '@/components/ui/button'
import { ContextMenuItem } from '@/components/ui/context-menu'
import { DropdownMenuItem } from '@/components/ui/dropdown-menu'
import { useConsoleProfile } from '@/hooks/use-console-profile'
import { getGenerationsLinkProps } from '@/lib/ai/generation-links'
import { useT } from '@/lib/i18n/translate'
import type { CompactFilterKey } from '@/lib/table-filters'
import { cn } from '@/lib/utils'
import { useAIAccess } from '../ai/_components/use-ai-access'
import { useProjectSupportsAI } from './AIPlanGate'

/** The AI product is on, the plan has it, and the member may read generations. */
function useGenerationsAvailable(projectId: string) {
  const { features } = useConsoleProfile()
  const { supportsAI } = useProjectSupportsAI(projectId)
  const { canSeeGenerations } = useAIAccess(projectId)
  return features.ai && supportsAI && canSeeGenerations
}

interface ViewGenerationsProps {
  projectId: string
  /** What the list opens filtered by. */
  filters: CompactFilterKey[]
}

/**
 * Link to the generations of a guardrail, an API key, a provider, a model or
 * a period. Like the menu item, nothing where generations can't be opened.
 */
export function ViewGenerationsButton({
  projectId,
  filters,
  className,
}: ViewGenerationsProps & { className?: string }) {
  const t = useT()
  if (!useGenerationsAvailable(projectId)) return null
  return (
    <Button
      variant="outline"
      size="sm"
      className={cn('h-8 text-[13px]', className)}
      asChild
    >
      <Link {...getGenerationsLinkProps(projectId, filters)}>
        {t('View generations')}
      </Link>
    </Button>
  )
}

/** The same link in a row's actions menu, or in its context menu. */
export function ViewGenerationsMenuItem({
  projectId,
  filters,
  menu = 'dropdown',
}: ViewGenerationsProps & { menu?: 'dropdown' | 'context' }) {
  const t = useT()
  if (!useGenerationsAvailable(projectId)) return null
  const Item = menu === 'context' ? ContextMenuItem : DropdownMenuItem
  return (
    <Item asChild>
      <Link
        {...getGenerationsLinkProps(projectId, filters)}
        className={menuItemRowClassName}
      >
        <MenuItemContent icon={ScrollText}>
          {t('View generations')}
        </MenuItemContent>
      </Link>
    </Item>
  )
}

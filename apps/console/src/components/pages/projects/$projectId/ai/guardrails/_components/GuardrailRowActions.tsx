import {
  Copy,
  ExternalLink,
  FileJson,
  Link2,
  Pencil,
  Square,
  Trash2,
} from 'lucide-react'
import type { Models } from '@appwrite.io/console'
import {
  MenuItemContent,
  MenuItemIcon,
} from '@/components/global/shared/ContextMenuIcon'
import { RowActionsMenuTrigger } from '@/components/global/shared/RowActionsMenuTrigger'
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuSeparator,
  DropdownMenuSub,
  DropdownMenuSubContent,
  DropdownMenuSubTrigger,
  DropdownMenuTrigger,
} from '@/components/ui/dropdown-menu'
import { guardrailFilter } from '@/lib/ai/generation-links'
import { useT } from '@/lib/i18n/translate'
import { fetchAIGuardrail } from '@/lib/react-query/hooks'
import {
  buildConsoleUrl,
  copyResourceAsJson,
  copyToClipboard,
  openInNewTab,
  openInNewWindow,
} from '@/lib/utils/context-menu'
import { openDialogAfterOverlayCloses } from '@/lib/utils/overlay-lock'
import { ViewGenerationsMenuItem } from '../../../shared/ViewGenerations'

interface GuardrailRowActionsProps {
  projectId: string
  guardrail: Models.AiGuardrail
  /** Whether the member may update and delete guardrails. */
  canWrite: boolean
  onUpdate: (guardrail: Models.AiGuardrail) => void
  onDelete: (guardrail: Models.AiGuardrail) => void
}

export function GuardrailRowActions({
  projectId,
  guardrail,
  canWrite,
  onUpdate,
  onDelete,
}: GuardrailRowActionsProps) {
  const t = useT()
  const href = buildConsoleUrl(
    `/projects/${projectId}/ai/guardrails?guardrailId=${encodeURIComponent(guardrail.$id)}`,
  )

  return (
    <DropdownMenu>
      <DropdownMenuTrigger asChild>
        <RowActionsMenuTrigger
          aria-label={`${t('Actions for')} ${guardrail.name}`}
        />
      </DropdownMenuTrigger>
      <DropdownMenuContent align="end" className="w-56">
        <DropdownMenuItem
          disabled={!canWrite}
          onClick={() =>
            openDialogAfterOverlayCloses(() => onUpdate(guardrail))
          }
        >
          <MenuItemContent icon={Pencil}>{t('Update')}</MenuItemContent>
        </DropdownMenuItem>
        <ViewGenerationsMenuItem
          projectId={projectId}
          filters={[guardrailFilter(guardrail.$id)]}
        />
        <DropdownMenuSeparator />
        <DropdownMenuSub>
          <DropdownMenuSubTrigger>
            <MenuItemIcon icon={Copy} />
            {t('Copy')}
          </DropdownMenuSubTrigger>
          <DropdownMenuSubContent>
            <DropdownMenuItem
              onClick={() => void copyToClipboard('ID', guardrail.$id)}
            >
              <MenuItemContent icon={Copy}>{t('Copy ID')}</MenuItemContent>
            </DropdownMenuItem>
            <DropdownMenuItem
              onClick={() => void copyToClipboard('Name', guardrail.name)}
            >
              <MenuItemContent icon={Copy}>{t('Copy name')}</MenuItemContent>
            </DropdownMenuItem>
            <DropdownMenuItem
              onClick={() => void copyToClipboard('Link', href)}
            >
              <MenuItemContent icon={Link2}>{t('Copy link')}</MenuItemContent>
            </DropdownMenuItem>
            <DropdownMenuItem
              onClick={() =>
                void copyResourceAsJson(() =>
                  fetchAIGuardrail(projectId, guardrail.$id),
                )
              }
            >
              <MenuItemContent icon={FileJson}>
                {t('Copy as JSON')}
              </MenuItemContent>
            </DropdownMenuItem>
          </DropdownMenuSubContent>
        </DropdownMenuSub>
        <DropdownMenuSeparator />
        <DropdownMenuItem onClick={() => openInNewTab(href)}>
          <MenuItemContent icon={ExternalLink}>
            {t('Open in new tab')}
          </MenuItemContent>
        </DropdownMenuItem>
        <DropdownMenuItem onClick={() => openInNewWindow(href)}>
          <MenuItemContent icon={Square}>
            {t('Open in new window')}
          </MenuItemContent>
        </DropdownMenuItem>
        <DropdownMenuSeparator />
        <DropdownMenuItem
          disabled={!canWrite}
          onClick={() =>
            openDialogAfterOverlayCloses(() => onDelete(guardrail))
          }
        >
          <MenuItemContent icon={Trash2}>{t('Delete')}</MenuItemContent>
        </DropdownMenuItem>
      </DropdownMenuContent>
    </DropdownMenu>
  )
}

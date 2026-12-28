import { Link } from '@tanstack/react-router'
import {
  Copy,
  ExternalLink,
  FileJson,
  LayoutList,
  Link2,
  Settings,
  Square,
  ToggleLeft,
  ToggleRight,
  Trash2,
} from 'lucide-react'
import type { Models } from '@appwrite.io/console'
import {
  MenuItemContent,
  MenuItemIcon,
  menuItemRowClassName,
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
import { providerFilter } from '@/lib/ai/generation-links'
import { providerUsageFilter } from '@/lib/ai/usage-links'
import { AI_PRODUCT_ICON } from '@/lib/ai/product-icon'
import { analyticsAttrs } from '@/lib/analytics-actions'
import { useT } from '@/lib/i18n/translate'
import { fetchAIProvider } from '@/lib/react-query/hooks'
import {
  buildConsoleUrl,
  copyResourceAsJson,
  copyToClipboard,
  openInNewTab,
  openInNewWindow,
} from '@/lib/utils/context-menu'
import { openDialogAfterOverlayCloses } from '@/lib/utils/overlay-lock'
import { ViewAIUsageMenuItem } from '../../../shared/ViewAIUsage'
import { ViewGenerationsMenuItem } from '../../../shared/ViewGenerations'
import { getCreateGenerationSearch } from '../../_components/CreateGenerationButton'

interface ProviderRowActionsProps {
  projectId: string
  provider: Models.AiProvider
  /** Whether the member may update and delete providers. */
  canWrite: boolean
  /** Whether the member may create generations. */
  canCreateGenerations: boolean
  /** An enable or disable request is running. */
  togglePending?: boolean
  onToggleEnabled: (provider: Models.AiProvider) => void
  onDelete: (provider: Models.AiProvider) => void
}

/** Row actions menu of a provider the project added. `appwrite` has none. */
export function ProviderRowActions({
  projectId,
  provider,
  canWrite,
  canCreateGenerations,
  togglePending = false,
  onToggleEnabled,
  onDelete,
}: ProviderRowActionsProps) {
  const t = useT()
  const params = { projectId, providerId: provider.$id }
  const providerHref = buildConsoleUrl(
    `/projects/${projectId}/ai/providers/${encodeURIComponent(provider.$id)}`,
  )

  return (
    <DropdownMenu>
      <DropdownMenuTrigger asChild>
        <RowActionsMenuTrigger
          aria-label={`${t('Actions for')} ${provider.name}`}
        />
      </DropdownMenuTrigger>
      <DropdownMenuContent align="end" className="w-56">
        <DropdownMenuItem asChild>
          <Link
            to="/projects/$projectId/ai/providers/$providerId"
            params={params}
            className={menuItemRowClassName}
          >
            <MenuItemContent icon={LayoutList}>{t('Models')}</MenuItemContent>
          </Link>
        </DropdownMenuItem>
        <DropdownMenuItem asChild>
          <Link
            to="/projects/$projectId/ai/providers/$providerId/settings"
            params={params}
            className={menuItemRowClassName}
          >
            <MenuItemContent icon={Settings}>{t('Settings')}</MenuItemContent>
          </Link>
        </DropdownMenuItem>
        <DropdownMenuSeparator />
        <DropdownMenuItem
          asChild
          disabled={!provider.enabled || !canCreateGenerations}
        >
          <Link
            to="/projects/$projectId/ai/generations"
            params={{ projectId }}
            search={getCreateGenerationSearch({ provider: provider.$id })}
            className={menuItemRowClassName}
            {...analyticsAttrs('create-generation')}
          >
            <MenuItemContent icon={AI_PRODUCT_ICON}>
              {t('Create generation')}
            </MenuItemContent>
          </Link>
        </DropdownMenuItem>
        <ViewGenerationsMenuItem
          projectId={projectId}
          filters={[providerFilter(provider.$id)]}
        />
        <ViewAIUsageMenuItem
          projectId={projectId}
          filters={[providerUsageFilter(provider.$id)]}
        />
        <DropdownMenuItem
          disabled={!canWrite || togglePending}
          onClick={() => onToggleEnabled(provider)}
        >
          <MenuItemContent icon={provider.enabled ? ToggleLeft : ToggleRight}>
            {provider.enabled ? t('Disable') : t('Enable')}
          </MenuItemContent>
        </DropdownMenuItem>
        <DropdownMenuSeparator />
        <DropdownMenuSub>
          <DropdownMenuSubTrigger>
            <MenuItemIcon icon={Copy} />
            {t('Copy')}
          </DropdownMenuSubTrigger>
          <DropdownMenuSubContent>
            <DropdownMenuItem
              onClick={() => void copyToClipboard('ID', provider.$id)}
            >
              <MenuItemContent icon={Copy}>{t('Copy ID')}</MenuItemContent>
            </DropdownMenuItem>
            <DropdownMenuItem
              onClick={() => void copyToClipboard('Name', provider.name)}
            >
              <MenuItemContent icon={Copy}>{t('Copy name')}</MenuItemContent>
            </DropdownMenuItem>
            <DropdownMenuItem
              onClick={() => void copyToClipboard('Link', providerHref)}
            >
              <MenuItemContent icon={Link2}>{t('Copy link')}</MenuItemContent>
            </DropdownMenuItem>
            <DropdownMenuItem
              onClick={() =>
                void copyResourceAsJson(() =>
                  fetchAIProvider(projectId, provider.$id),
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
        <DropdownMenuItem onClick={() => openInNewTab(providerHref)}>
          <MenuItemContent icon={ExternalLink}>
            {t('Open in new tab')}
          </MenuItemContent>
        </DropdownMenuItem>
        <DropdownMenuItem onClick={() => openInNewWindow(providerHref)}>
          <MenuItemContent icon={Square}>
            {t('Open in new window')}
          </MenuItemContent>
        </DropdownMenuItem>
        <DropdownMenuSeparator />
        <DropdownMenuItem
          disabled={!canWrite}
          onClick={() => openDialogAfterOverlayCloses(() => onDelete(provider))}
        >
          <MenuItemContent icon={Trash2}>{t('Delete')}</MenuItemContent>
        </DropdownMenuItem>
      </DropdownMenuContent>
    </DropdownMenu>
  )
}

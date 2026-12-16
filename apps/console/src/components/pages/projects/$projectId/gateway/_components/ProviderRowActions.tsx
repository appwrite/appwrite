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
import { useConsoleProfile } from '@/hooks/use-console-profile'
import { AI_PRODUCT_ICON } from '@/lib/ai/product-icon'
import { analyticsAttrs } from '@/lib/analytics-actions'
import type { GatewayProvider } from '@/lib/appwrite/gateway'
import { useT } from '@/lib/i18n/translate'
import { fetchGatewayProvider } from '@/lib/react-query/hooks'
import {
  buildConsoleUrl,
  copyResourceAsJson,
  copyToClipboard,
  openInNewTab,
  openInNewWindow,
} from '@/lib/utils/context-menu'
import { openDialogAfterOverlayCloses } from '@/lib/utils/overlay-lock'
import { getCreateGenerationSearch } from './CreateGenerationButton'

interface ProviderRowActionsProps {
  projectId: string
  provider: GatewayProvider
  /** Whether the member may update and delete providers. */
  canWrite: boolean
  /** Whether the member may create generations. */
  canCreateGenerations: boolean
  /** An enable or disable request is running. */
  togglePending?: boolean
  onToggleEnabled: (provider: GatewayProvider) => void
  onDelete: (provider: GatewayProvider) => void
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
  const { features } = useConsoleProfile()
  const params = { projectId, providerId: provider.$id }
  const providerHref = buildConsoleUrl(
    `/projects/${projectId}/gateway/providers/${encodeURIComponent(provider.$id)}`,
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
            to="/projects/$projectId/gateway/providers/$providerId"
            params={params}
            className={menuItemRowClassName}
          >
            <MenuItemContent icon={LayoutList}>{t('Models')}</MenuItemContent>
          </Link>
        </DropdownMenuItem>
        <DropdownMenuItem asChild>
          <Link
            to="/projects/$projectId/gateway/providers/$providerId/settings"
            params={params}
            className={menuItemRowClassName}
          >
            <MenuItemContent icon={Settings}>{t('Settings')}</MenuItemContent>
          </Link>
        </DropdownMenuItem>
        <DropdownMenuSeparator />
        {features.ai ? (
          <DropdownMenuItem
            asChild
            disabled={!provider.enabled || !canCreateGenerations}
          >
            <Link
              to="/projects/$projectId/ai"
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
        ) : null}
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
                  fetchGatewayProvider(projectId, provider.$id),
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

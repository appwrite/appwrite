import type { Models } from '@appwrite.io/console'
import {
  ContextMenu,
  ContextMenuContent,
  ContextMenuItem,
  ContextMenuSeparator,
  ContextMenuSub,
  ContextMenuSubContent,
  ContextMenuSubTrigger,
  ContextMenuTrigger,
} from '@/components/ui/context-menu'
import {
  FileText,
  Globe,
  Pencil,
  Copy,
  Link2,
  FileJson,
  ExternalLink,
  Square,
  Trash2,
} from 'lucide-react'
import { fetchProxyRule } from '@/lib/react-query/hooks'
import {
  copyResourceAsJson,
  copyToClipboard,
  openInNewTab,
  openInNewWindow,
} from '@/lib/utils/context-menu'
import { canViewRuleLogs } from '@/lib/utils/proxy-domains'
import { ContextMenuIcon } from '@/components/global/shared/ContextMenuIcon'
import { useT } from '@/lib/i18n/translate'
import { openDialogAfterOverlayCloses } from '@/lib/utils/overlay-lock'
import { domainUrl } from '@/lib/domains/url'
import { useVisitUrl } from '@/hooks/use-visit-url'
import { DomainMonitorContextMenuItem } from '@/components/pages/projects/$projectId/monitors/_components/DomainMonitor'

interface ProxyRuleContextMenuProps {
  projectId: string
  rule: Models.ProxyRule
  onViewLogs: (rule: Models.ProxyRule) => void
  onUpdate?: (rule: Models.ProxyRule) => void
  onRecords: (rule: Models.ProxyRule) => void
  onDelete: (rule: Models.ProxyRule) => void
  /** Offers the domain's uptime monitor; function and site domains serve a page to check. */
  uptime?: boolean
  children: React.ReactNode
}

export function ProxyRuleContextMenu({
  projectId,
  rule,
  onViewLogs,
  onUpdate,
  onRecords,
  onDelete,
  uptime = false,
  children,
}: ProxyRuleContextMenuProps) {
  const t = useT()
  const visitUrl = useVisitUrl()
  const ruleUrl = domainUrl(rule.domain)

  return (
    <ContextMenu>
      <ContextMenuTrigger asChild>{children}</ContextMenuTrigger>
      <ContextMenuContent className="w-56">
        <ContextMenuItem
          onSelect={() => openDialogAfterOverlayCloses(() => onRecords(rule))}
        >
          <ContextMenuIcon icon={Globe} />
          {t('DNS Records')}
        </ContextMenuItem>
        {canViewRuleLogs(rule) && (
          <ContextMenuItem
            onSelect={() =>
              openDialogAfterOverlayCloses(() => onViewLogs(rule))
            }
          >
            <ContextMenuIcon icon={FileText} />
            {t('View logs')}
          </ContextMenuItem>
        )}
        {onUpdate && (
          <ContextMenuItem
            onSelect={() => openDialogAfterOverlayCloses(() => onUpdate(rule))}
          >
            <ContextMenuIcon icon={Pencil} />
            {t('Update')}
          </ContextMenuItem>
        )}
        {uptime && (
          <DomainMonitorContextMenuItem projectId={projectId} rule={rule} />
        )}
        <ContextMenuSeparator />
        <ContextMenuSub>
          <ContextMenuSubTrigger>
            <ContextMenuIcon icon={Copy} />
            {t('Copy')}
          </ContextMenuSubTrigger>
          <ContextMenuSubContent>
            <ContextMenuItem onSelect={() => copyToClipboard('ID', rule.$id)}>
              <ContextMenuIcon icon={Copy} />
              {t('Copy ID')}
            </ContextMenuItem>
            <ContextMenuItem
              onSelect={() => copyToClipboard('Domain', rule.domain)}
            >
              <ContextMenuIcon icon={Copy} />
              {t('Copy domain')}
            </ContextMenuItem>
            <ContextMenuItem onSelect={() => copyToClipboard('Link', ruleUrl)}>
              <ContextMenuIcon icon={Link2} />
              {t('Copy link')}
            </ContextMenuItem>
            <ContextMenuItem
              onSelect={() =>
                void copyResourceAsJson(() =>
                  fetchProxyRule(projectId, rule.$id),
                )
              }
            >
              <ContextMenuIcon icon={FileJson} />
              {t('Copy as JSON')}
            </ContextMenuItem>
          </ContextMenuSubContent>
        </ContextMenuSub>
        <ContextMenuSeparator />
        <ContextMenuItem onSelect={() => openInNewTab(visitUrl(rule.domain))}>
          <ContextMenuIcon icon={ExternalLink} />
          {t('Open in new tab')}
        </ContextMenuItem>
        <ContextMenuItem
          onSelect={() => openInNewWindow(visitUrl(rule.domain))}
        >
          <ContextMenuIcon icon={Square} />
          {t('Open in new window')}
        </ContextMenuItem>
        <ContextMenuSeparator />
        <ContextMenuItem
          onSelect={() => openDialogAfterOverlayCloses(() => onDelete(rule))}
        >
          <ContextMenuIcon icon={Trash2} />
          {t('Delete')}
        </ContextMenuItem>
      </ContextMenuContent>
    </ContextMenu>
  )
}

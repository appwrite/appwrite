import type { ReactNode } from 'react'
import type { Models } from '@appwrite.io/console'
import { useNavigate } from '@tanstack/react-router'
import {
  Copy,
  ExternalLink,
  Eye,
  FileJson,
  Link2,
  List,
  Settings,
  Square,
  Tags,
  Trash2,
  type LucideIcon,
} from 'lucide-react'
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
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuSeparator,
  DropdownMenuSub,
  DropdownMenuSubContent,
  DropdownMenuSubTrigger,
  DropdownMenuTrigger,
} from '@/components/ui/dropdown-menu'
import { RowActionsMenuTrigger } from '@/components/global/shared/RowActionsMenuTrigger'
import {
  ContextMenuIcon,
  MenuItemContent,
  MenuItemIcon,
} from '@/components/global/shared/ContextMenuIcon'
import { fetchIssue } from '@/lib/react-query/hooks'
import {
  buildConsoleUrl,
  copyResourceAsJson,
  copyToClipboard,
  openInNewTab,
  openInNewWindow,
} from '@/lib/utils/context-menu'
import { openDialogAfterOverlayCloses } from '@/lib/utils/overlay-lock'
import { useT } from '@/lib/i18n/translate'

type Tab = 'overview' | 'events' | 'tags' | 'settings'

const TABS: { id: Tab; label: string; icon: LucideIcon }[] = [
  { id: 'overview', label: 'Overview', icon: Eye },
  { id: 'events', label: 'Events', icon: List },
  { id: 'tags', label: 'Tags', icon: Tags },
  { id: 'settings', label: 'Settings', icon: Settings },
]

type IssueMenuProps = {
  projectId: string
  issue: Models.ErrorIssue
  onDelete: (issue: Models.ErrorIssue) => void
  /** Hides Settings and Delete, for members who cannot change issues. */
  readOnly?: boolean
}

function useIssueMenu({ projectId, issue, readOnly }: IssueMenuProps) {
  const navigate = useNavigate()
  const href = buildConsoleUrl(`/projects/${projectId}/errors/${issue.$id}`)
  const tabs = TABS.filter((tab) => !readOnly || tab.id !== 'settings')
  const openTab = (tab: Tab) =>
    void navigate({
      to:
        tab === 'overview'
          ? '/projects/$projectId/errors/$issueId'
          : `/projects/$projectId/errors/$issueId/${tab}`,
      params: { projectId, issueId: issue.$id },
    })
  const copyJson = () =>
    void copyResourceAsJson(() => fetchIssue(projectId, issue.$id))
  return { href, tabs, openTab, copyJson }
}

/** Right-click actions on an issue row, alongside its row menu. */
export function IssueContextMenu({
  children,
  ...props
}: IssueMenuProps & { children: ReactNode }) {
  const t = useT()
  const { issue, onDelete, readOnly } = props
  const { href, tabs, openTab, copyJson } = useIssueMenu(props)

  return (
    <ContextMenu>
      <ContextMenuTrigger asChild>{children}</ContextMenuTrigger>
      <ContextMenuContent className="w-56">
        {tabs.map((tab) => (
          <ContextMenuItem key={tab.id} onSelect={() => openTab(tab.id)}>
            <ContextMenuIcon icon={tab.icon} />
            {t(tab.label)}
          </ContextMenuItem>
        ))}
        <ContextMenuSeparator />
        <ContextMenuSub>
          <ContextMenuSubTrigger>
            <ContextMenuIcon icon={Copy} />
            {t('Copy')}
          </ContextMenuSubTrigger>
          <ContextMenuSubContent>
            <ContextMenuItem onSelect={() => copyToClipboard('ID', issue.$id)}>
              <ContextMenuIcon icon={Copy} />
              {t('Copy ID')}
            </ContextMenuItem>
            <ContextMenuItem
              onSelect={() => copyToClipboard('Title', issue.title)}
            >
              <ContextMenuIcon icon={Copy} />
              {t('Copy title')}
            </ContextMenuItem>
            <ContextMenuItem onSelect={() => copyToClipboard('Link', href)}>
              <ContextMenuIcon icon={Link2} />
              {t('Copy link')}
            </ContextMenuItem>
            <ContextMenuItem onSelect={copyJson}>
              <ContextMenuIcon icon={FileJson} />
              {t('Copy as JSON')}
            </ContextMenuItem>
          </ContextMenuSubContent>
        </ContextMenuSub>
        <ContextMenuSeparator />
        <ContextMenuItem onSelect={() => openInNewTab(href)}>
          <ContextMenuIcon icon={ExternalLink} />
          {t('Open in new tab')}
        </ContextMenuItem>
        <ContextMenuItem onSelect={() => openInNewWindow(href)}>
          <ContextMenuIcon icon={Square} />
          {t('Open in new window')}
        </ContextMenuItem>
        {!readOnly && (
          <>
            <ContextMenuSeparator />
            <ContextMenuItem
              onSelect={() =>
                openDialogAfterOverlayCloses(() => onDelete(issue))
              }
            >
              <ContextMenuIcon icon={Trash2} />
              {t('Delete')}
            </ContextMenuItem>
          </>
        )}
      </ContextMenuContent>
    </ContextMenu>
  )
}

/** The row "⋯" menu: the same actions, order and icons as {@link IssueContextMenu}. */
export function IssueRowMenu(props: IssueMenuProps) {
  const t = useT()
  const { issue, onDelete, readOnly } = props
  const { href, tabs, openTab, copyJson } = useIssueMenu(props)

  return (
    <div onClick={(event) => event.stopPropagation()}>
      <DropdownMenu>
        <DropdownMenuTrigger asChild>
          <RowActionsMenuTrigger />
        </DropdownMenuTrigger>
        <DropdownMenuContent align="end" className="w-56">
          {tabs.map((tab) => (
            <DropdownMenuItem key={tab.id} onClick={() => openTab(tab.id)}>
              <MenuItemContent icon={tab.icon}>{t(tab.label)}</MenuItemContent>
            </DropdownMenuItem>
          ))}
          <DropdownMenuSeparator />
          <DropdownMenuSub>
            <DropdownMenuSubTrigger>
              <MenuItemIcon icon={Copy} />
              {t('Copy')}
            </DropdownMenuSubTrigger>
            <DropdownMenuSubContent>
              <DropdownMenuItem
                onClick={() => copyToClipboard('ID', issue.$id)}
              >
                <MenuItemContent icon={Copy}>{t('Copy ID')}</MenuItemContent>
              </DropdownMenuItem>
              <DropdownMenuItem
                onClick={() => copyToClipboard('Title', issue.title)}
              >
                <MenuItemContent icon={Copy}>{t('Copy title')}</MenuItemContent>
              </DropdownMenuItem>
              <DropdownMenuItem onClick={() => copyToClipboard('Link', href)}>
                <MenuItemContent icon={Link2}>{t('Copy link')}</MenuItemContent>
              </DropdownMenuItem>
              <DropdownMenuItem onClick={copyJson}>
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
          {!readOnly && (
            <>
              <DropdownMenuSeparator />
              <DropdownMenuItem
                onClick={() =>
                  openDialogAfterOverlayCloses(() => onDelete(issue))
                }
              >
                <MenuItemContent icon={Trash2}>{t('Delete')}</MenuItemContent>
              </DropdownMenuItem>
            </>
          )}
        </DropdownMenuContent>
      </DropdownMenu>
    </div>
  )
}

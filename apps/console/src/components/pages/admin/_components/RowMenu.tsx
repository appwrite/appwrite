import { Fragment, type ComponentType, type ReactNode } from 'react'
import {
  Copy,
  ExternalLink,
  FileJson,
  Link2,
  Square,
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
import { MenuItemContent } from '@/components/global/shared/ContextMenuIcon'
import { RowActionsMenuTrigger } from '@/components/global/shared/RowActionsMenuTrigger'
import {
  buildConsoleUrl,
  copyResourceAsJson,
  copyToClipboard,
  openInNewTab,
  openInNewWindow,
} from '@/lib/utils/context-menu'
import { openDialogAfterOverlayCloses } from '@/lib/utils/overlay-lock'

export type AdminMenuItem = {
  label: string
  icon: LucideIcon
  disabled?: boolean
} & (
  | { onSelect: () => void; items?: undefined }
  /** A submenu: for actions that should take a deliberate step to reach. */
  | { items: AdminMenuItem[]; onSelect?: undefined }
)

/**
 * One row's menu, in the Console's order: the tabs of the row's page, what
 * staff can do to it, Copy, Open in new tab or window, then delete, remove
 * or block. The ⋯ button and a right-click on the row open the same menu,
 * so the two never differ.
 */
export type AdminMenu = {
  /** Names the ⋯ button: `site` reads "site actions". */
  noun: string
  /** Sections of the row's page, opened directly. No verbs. */
  tabs?: AdminMenuItem[]
  actions?: AdminMenuItem[]
  copy: {
    id: string
    name?: string
    /** More values worth copying, after the name: an email, a project ID. */
    values?: { label: string; value: string | null | undefined }[]
    /** The resource as the API returns it. */
    json?: () => unknown
  }
  /** The row's own page, for Copy link and Open in new tab or window. */
  href?: string
  /** Delete, remove or block. Not red: the confirm dialog is. */
  last?: AdminMenuItem[]
}

type Kit = {
  Item: ComponentType<{
    onSelect?: (event: Event) => void
    disabled?: boolean
    children?: ReactNode
  }>
  Separator: ComponentType
  Sub: ComponentType<{ children?: ReactNode }>
  SubTrigger: ComponentType<{ children?: ReactNode; disabled?: boolean }>
  SubContent: ComponentType<{ children?: ReactNode; className?: string }>
}

const DROPDOWN: Kit = {
  Item: DropdownMenuItem,
  Separator: DropdownMenuSeparator,
  Sub: DropdownMenuSub,
  SubTrigger: DropdownMenuSubTrigger,
  SubContent: DropdownMenuSubContent,
}

const CONTEXT: Kit = {
  Item: ContextMenuItem,
  Separator: ContextMenuSeparator,
  Sub: ContextMenuSub,
  SubTrigger: ContextMenuSubTrigger,
  SubContent: ContextMenuSubContent,
}

const CONTENT_CLASSNAME = 'w-56'

/** `project ID` becomes `Project ID copied to clipboard`. */
function capitalized(label: string) {
  return label.charAt(0).toUpperCase() + label.slice(1)
}

function copyItems(menu: AdminMenu): AdminMenuItem[] {
  const { id, name, values = [], json } = menu.copy
  const items: AdminMenuItem[] = [
    { label: 'Copy ID', icon: Copy, onSelect: () => void copyToClipboard('ID', id) },
  ]
  if (name) {
    items.push({ label: 'Copy name', icon: Copy, onSelect: () => void copyToClipboard('Name', name) })
  }
  for (const { label, value } of values) {
    if (!value) continue
    items.push({
      label: `Copy ${label}`,
      icon: Copy,
      onSelect: () => void copyToClipboard(capitalized(label), value),
    })
  }
  if (menu.href) {
    const href = menu.href
    items.push({
      label: 'Copy link',
      icon: Link2,
      onSelect: () => void copyToClipboard('Link', buildConsoleUrl(href)),
    })
  }
  if (json) {
    items.push({ label: 'Copy as JSON', icon: FileJson, onSelect: () => void copyResourceAsJson(json) })
  }
  return items
}

function linkItems(href: string | undefined): AdminMenuItem[] {
  if (!href) return []
  return [
    { label: 'Open in new tab', icon: ExternalLink, onSelect: () => openInNewTab(buildConsoleUrl(href)) },
    { label: 'Open in new window', icon: Square, onSelect: () => openInNewWindow(buildConsoleUrl(href)) },
  ]
}

function MenuItems({ menu, kit }: { menu: AdminMenu; kit: Kit }) {
  const { Item, Separator, Sub, SubTrigger, SubContent } = kit
  // Actions open dialogs, which must wait for the menu to let go of the page.
  const later = (entry: AdminMenuItem): AdminMenuItem =>
    entry.items
      ? { ...entry, items: entry.items.map(later) }
      : { ...entry, onSelect: () => openDialogAfterOverlayCloses(entry.onSelect) }
  const item = (entry: AdminMenuItem): ReactNode =>
    entry.items ? (
      <Sub key={entry.label}>
        <SubTrigger disabled={entry.disabled}>
          <MenuItemContent icon={entry.icon}>{entry.label}</MenuItemContent>
        </SubTrigger>
        <SubContent className={CONTENT_CLASSNAME}>{entry.items.map(item)}</SubContent>
      </Sub>
    ) : (
      <Item key={entry.label} disabled={entry.disabled} onSelect={entry.onSelect}>
        <MenuItemContent icon={entry.icon}>{entry.label}</MenuItemContent>
      </Item>
    )
  const groups: ReactNode[] = [
    menu.tabs?.length ? menu.tabs.map(item) : null,
    menu.actions?.length ? menu.actions.map((entry) => item(later(entry))) : null,
    <Sub key="copy">
      <SubTrigger>
        <MenuItemContent icon={Copy}>Copy</MenuItemContent>
      </SubTrigger>
      <SubContent className="w-48">{copyItems(menu).map(item)}</SubContent>
    </Sub>,
    menu.href ? linkItems(menu.href).map(item) : null,
    menu.last?.length ? menu.last.map((entry) => item(later(entry))) : null,
  ].filter((group) => group !== null)

  return (
    <>
      {groups.map((group, index) => (
        <Fragment key={index}>
          {index > 0 ? <Separator /> : null}
          {group}
        </Fragment>
      ))}
    </>
  )
}

/** The ⋯ button at the end of a row, or `trigger` in its place. */
export function AdminRowMenu({
  menu,
  trigger,
}: {
  menu: AdminMenu
  trigger?: ReactNode
}) {
  return (
    <DropdownMenu>
      <DropdownMenuTrigger asChild>
        {trigger ?? <RowActionsMenuTrigger aria-label={`${menu.noun} actions`} />}
      </DropdownMenuTrigger>
      <DropdownMenuContent align="end" className={CONTENT_CLASSNAME}>
        <MenuItems menu={menu} kit={DROPDOWN} />
      </DropdownMenuContent>
    </DropdownMenu>
  )
}

/** Right-click on `children` opens `menu`. */
export function AdminContextMenu({
  menu,
  children,
}: {
  menu: AdminMenu | null | undefined
  children: ReactNode
}) {
  if (!menu) return <>{children}</>
  return (
    <ContextMenu>
      <ContextMenuTrigger asChild>{children}</ContextMenuTrigger>
      <ContextMenuContent className={CONTENT_CLASSNAME}>
        <MenuItems menu={menu} kit={CONTEXT} />
      </ContextMenuContent>
    </ContextMenu>
  )
}

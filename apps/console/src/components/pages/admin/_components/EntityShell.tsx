import type { ComponentType, ReactNode } from 'react'
import { ChevronDown, type LucideIcon } from 'lucide-react'
import { CopyableId } from '@/components/global/shared/CopyableId'
import { Button } from '@/components/ui/button'
import { ADMIN_ENTITY_ICONS, ADMIN_ENTITY_LABELS, type AdminEntity } from '@/lib/admin/entities'
import type { AdminAction, AdminActionSearch } from '@/lib/admin/search'
import { SplitLayout } from './Columns'
import { useEntityMenu } from './EntityMenu'
import {
  CountChip,
  NavGroup,
  NavItem,
  PANE_BUTTON_CLASSNAME,
  PaneTitleRow,
} from './Pane'
import { AdminRowMenu, type AdminMenuItem } from './RowMenu'
import { useAdminSearch } from './use-admin-search'

export type EntitySection = {
  id: string
  label: string
  icon: ComponentType<{ className?: string }>
  /** Heading the section is listed under, such as Billing. */
  group: string
  count?: number
}

export type EntityAction = {
  /** Opens this action from the URL; or `onSelect` runs instead. */
  action?: AdminAction
  onSelect?: () => void
  label: string
  icon: LucideIcon
  fields?: AdminActionSearch
  destructive?: boolean
  /** A submenu in place of an action, for what must not be one click away. */
  items?: EntityAction[]
}

/**
 * A user, organization or project: its sections in a column under its name,
 * with every action in one menu, and the open section beside it. The section
 * and any open action live in the URL.
 */
export function EntityShell({
  entity,
  badges,
  sections,
  section,
  actions,
  children,
}: {
  entity: AdminEntity
  badges?: ReactNode
  sections: EntitySection[]
  section: string
  actions: EntityAction[]
  children: ReactNode
}) {
  const { setSearch } = useAdminSearch()
  const groups = [...new Set(sections.map((item) => item.group))]
  const Icon = ADMIN_ENTITY_ICONS[entity.kind]

  return (
    <SplitLayout
      sidebar={
        <>
          <PaneTitleRow title={entity.name ?? entity.id}>
            <ActionsMenu entity={entity} actions={actions} />
          </PaneTitleRow>
          <div className="min-h-0 flex-1 overflow-y-auto">
            {/* Badges share the kind's row, which keeps its height whether
                they have loaded or not, so the sections below never move. */}
            <div className="space-y-2.5 border-b border-border px-4 py-3">
              <div className="flex h-[22px] items-center justify-between gap-2">
                <div className="flex min-w-0 items-center gap-2 text-[12px] text-muted-foreground">
                  <Icon className="h-3.5 w-3.5 shrink-0" />
                  <span className="truncate">{ADMIN_ENTITY_LABELS[entity.kind]}</span>
                </div>
                <div className="flex shrink-0 items-center gap-1.5">{badges}</div>
              </div>
              <CopyableId id={entity.id} size="sm" maxWidth={220} />
            </div>
            <nav
              className="space-y-4 px-4 py-3"
              aria-label={`${ADMIN_ENTITY_LABELS[entity.kind]} sections`}
            >
              {groups.map((group) => (
                <NavGroup key={group} label={group}>
                  {sections
                    .filter((item) => item.group === group)
                    .map((item) => (
                      <NavItem
                        key={item.id}
                        icon={item.icon}
                        label={item.label}
                        active={item.id === section}
                        onClick={() =>
                          setSearch(
                            // A section's list filters stay with it.
                            {
                              section: item.id,
                              q: undefined,
                              status: undefined,
                              project: undefined,
                              type: undefined,
                              resource: undefined,
                              detection: undefined,
                            },
                            { replace: false },
                          )
                        }
                        trailing={<CountChip value={item.count} />}
                      />
                    ))}
                </NavGroup>
              ))}
            </nav>
          </div>
        </>
      }
    >
      {children}
    </SplitLayout>
  )
}

/**
 * Every action of the open entity, in the order of its rows' menus: actions,
 * Pin, Copy, open in a new tab or window, then block. The page's sections
 * sit beside it, so it lists no tabs.
 */
function ActionsMenu({
  entity,
  actions,
}: {
  entity: AdminEntity
  actions: EntityAction[]
}) {
  const { openAction } = useAdminSearch()
  const entityMenu = useEntityMenu()
  const item = (entry: EntityAction): AdminMenuItem =>
    entry.items
      ? { label: entry.label, icon: entry.icon, items: entry.items.map(item) }
      : {
          label: entry.label,
          icon: entry.icon,
          onSelect: () =>
            entry.action ? openAction(entry.action, entry.fields) : entry.onSelect?.(),
        }
  const menu = {
    ...entityMenu(entity, {
      actions: actions.filter((entry) => !entry.destructive).map(item),
    }),
    tabs: undefined,
    last: actions.filter((entry) => entry.destructive).map(item),
  }

  return (
    <AdminRowMenu
      menu={menu}
      trigger={
        <Button size="sm" variant="outline" className={PANE_BUTTON_CLASSNAME}>
          Actions
          <ChevronDown className="h-3.5 w-3.5 text-muted-foreground" />
        </Button>
      }
    />
  )
}

/** A section that scrolls under its own title row. */
export function SectionPane({
  title,
  actions,
  toolbar,
  children,
}: {
  title: ReactNode
  actions?: ReactNode
  toolbar?: ReactNode
  children: ReactNode
}) {
  return (
    <>
      <PaneTitleRow title={title}>{actions}</PaneTitleRow>
      {toolbar}
      <div className="flex min-h-0 flex-1 flex-col overflow-y-auto">
        {children}
      </div>
    </>
  )
}

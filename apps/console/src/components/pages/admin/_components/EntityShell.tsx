import type { ComponentType, ReactNode } from 'react'
import { ChevronDown, Pin, PinOff } from 'lucide-react'
import { CopyableId } from '@/components/global/shared/CopyableId'
import { Button } from '@/components/ui/button'
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuSeparator,
  DropdownMenuTrigger,
} from '@/components/ui/dropdown-menu'
import {
  ADMIN_ENTITY_LABELS,
  useAdminEntities,
  type AdminEntity,
} from '@/lib/admin/entities'
import type { AdminAction, AdminActionSearch } from '@/lib/admin/search'
import { SplitLayout } from './Columns'
import {
  CountChip,
  NavGroup,
  NavItem,
  PANE_BUTTON_CLASSNAME,
  PaneTitleRow,
} from './Pane'
import { ENTITY_ICONS } from './Rail'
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
  icon: ComponentType<{ className?: string }>
  fields?: AdminActionSearch
  destructive?: boolean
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
  const Icon = ENTITY_ICONS[entity.kind]

  return (
    <SplitLayout
      sidebar={
        <>
          <PaneTitleRow title={entity.name ?? entity.id}>
            <ActionsMenu entity={entity} actions={actions} />
          </PaneTitleRow>
          <div className="min-h-0 flex-1 overflow-y-auto">
            <div className="space-y-2.5 border-b border-border px-4 py-3">
              <div className="flex items-center gap-2 text-[12px] text-muted-foreground">
                <Icon className="h-3.5 w-3.5 shrink-0" />
                {ADMIN_ENTITY_LABELS[entity.kind]}
              </div>
              <CopyableId id={entity.id} size="sm" maxWidth={220} />
              {badges ? (
                <div className="flex flex-wrap items-center gap-1.5">{badges}</div>
              ) : null}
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
                            { section: item.id, q: undefined },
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

/** Every action of the open entity, destructive ones last. */
function ActionsMenu({
  entity,
  actions,
}: {
  entity: AdminEntity
  actions: EntityAction[]
}) {
  const { openAction } = useAdminSearch()
  const { isPinned, togglePinned } = useAdminEntities()
  const pinned = isPinned(entity)
  const safe = actions.filter((item) => !item.destructive)
  const destructive = actions.filter((item) => item.destructive)
  const run = (item: EntityAction) =>
    item.action ? openAction(item.action, item.fields) : item.onSelect?.()

  return (
    <DropdownMenu>
      <DropdownMenuTrigger asChild>
        <Button
          size="sm"
          variant="outline"
          className={PANE_BUTTON_CLASSNAME}
        >
          Actions
          <ChevronDown className="h-3.5 w-3.5 text-muted-foreground" />
        </Button>
      </DropdownMenuTrigger>
      <DropdownMenuContent align="end" className="w-60">
        {safe.map((item) => (
          <DropdownMenuItem key={item.label} onSelect={() => run(item)}>
            <item.icon className="h-4 w-4" />
            {item.label}
          </DropdownMenuItem>
        ))}
        <DropdownMenuSeparator />
        <DropdownMenuItem onSelect={() => togglePinned(entity)}>
          {pinned ? <PinOff className="h-4 w-4" /> : <Pin className="h-4 w-4" />}
          {pinned ? 'Unpin from explorer' : 'Pin to explorer'}
        </DropdownMenuItem>
        {destructive.length > 0 ? <DropdownMenuSeparator /> : null}
        {destructive.map((item) => (
          <DropdownMenuItem
            key={item.label}
            variant="destructive"
            onSelect={() => run(item)}
          >
            <item.icon className="h-4 w-4" />
            {item.label}
          </DropdownMenuItem>
        ))}
      </DropdownMenuContent>
    </DropdownMenu>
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

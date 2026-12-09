import type { ComponentType, ReactNode } from 'react'
import { Pin, PinOff } from 'lucide-react'
import { CopyableId } from '@/components/global/shared/CopyableId'
import { Button } from '@/components/ui/button'
import {
  ResizableHandle,
  ResizablePanel,
  ResizablePanelGroup,
} from '@/components/ui/resizable'
import {
  ADMIN_ENTITY_LABELS,
  useAdminEntities,
  type AdminEntity,
} from '@/lib/admin/entities'
import type { AdminAction, AdminActionSearch } from '@/lib/admin/search'
import { verticalPanelResizeHandleClass } from '@/lib/layout/horizontal-resize'
import { CountChip, NavGroup, NavItem, PANE_HEADER_CLASSNAME } from './Pane'
import { useAdminSearch } from './use-admin-search'

export type EntitySection = {
  id: string
  label: string
  icon: ComponentType<{ className?: string }>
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
 * A user, organization or project: its sections and actions in a column, the
 * open section beside it. The section and any open action live in the URL.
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
  const { setSearch, openAction } = useAdminSearch()
  const { isPinned, togglePinned } = useAdminEntities()
  const pinned = isPinned(entity)

  return (
    <ResizablePanelGroup
      direction="horizontal"
      autoSaveId="admin-entity"
      className="h-full min-h-0 min-w-0 flex-1"
    >
      <ResizablePanel defaultSize={24} minSize={16} maxSize={36} className="min-w-0">
        <div className="flex h-full min-h-0 min-w-0 flex-col overflow-hidden">
          <div className={PANE_HEADER_CLASSNAME}>
            <div className="min-w-0">
              <p className="truncate text-[11px] font-semibold uppercase tracking-wider text-muted-foreground">
                {ADMIN_ENTITY_LABELS[entity.kind]}
              </p>
              <h2
                className="truncate text-[14px] font-semibold text-foreground"
                title={entity.name ?? entity.id}
              >
                {entity.name ?? entity.id}
              </h2>
            </div>
            <Button
              size="icon"
              variant="ghost"
              className="h-8 w-8 shrink-0 cursor-pointer"
              aria-label={pinned ? 'Unpin' : 'Pin'}
              title={pinned ? 'Unpin' : 'Pin'}
              onClick={() => togglePinned(entity)}
            >
              {pinned ? (
                <PinOff className="h-3.5 w-3.5" />
              ) : (
                <Pin className="h-3.5 w-3.5" />
              )}
            </Button>
          </div>
          <div className="min-h-0 flex-1 space-y-4 overflow-y-auto px-4 py-3">
            <div className="flex flex-wrap items-center gap-1.5 px-1">
              <CopyableId id={entity.id} size="sm" maxWidth={200} />
              {badges}
            </div>
            <NavGroup label="Sections">
              {sections.map((item) => (
                <NavItem
                  key={item.id}
                  icon={item.icon}
                  label={item.label}
                  active={item.id === section}
                  onClick={() => setSearch({ section: item.id }, { replace: false })}
                  trailing={<CountChip value={item.count} />}
                />
              ))}
            </NavGroup>
            {actions.length > 0 ? (
              <NavGroup label="Actions">
                {actions.map((item) => (
                  <NavItem
                    key={item.label}
                    icon={item.icon}
                    label={item.label}
                    tone={item.destructive ? 'destructive' : undefined}
                    onClick={() =>
                      item.action
                        ? openAction(item.action, item.fields)
                        : item.onSelect?.()
                    }
                  />
                ))}
              </NavGroup>
            ) : null}
          </div>
        </div>
      </ResizablePanel>
      <ResizableHandle className={verticalPanelResizeHandleClass()} />
      <ResizablePanel defaultSize={76} minSize={50} className="min-w-0">
        <div className="flex h-full min-h-0 min-w-0 flex-col overflow-hidden">
          {children}
        </div>
      </ResizablePanel>
    </ResizablePanelGroup>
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
      <div className={PANE_HEADER_CLASSNAME}>
        <h2 className="flex min-h-8 min-w-0 items-center truncate text-[12px] font-semibold uppercase tracking-wider text-muted-foreground">
          {title}
        </h2>
        {actions ? (
          <div className="ms-auto flex min-h-8 items-center gap-2">{actions}</div>
        ) : null}
      </div>
      {toolbar}
      <div className="min-h-0 flex-1 overflow-y-auto">{children}</div>
    </>
  )
}

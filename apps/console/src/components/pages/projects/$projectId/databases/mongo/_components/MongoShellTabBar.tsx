import { useEffect, useRef, useState } from 'react'
import {
  DndContext,
  DragOverlay,
  KeyboardSensor,
  PointerSensor,
  closestCenter,
  type DragEndEvent,
  type DragStartEvent,
  useSensor,
  useSensors,
} from '@dnd-kit/core'
import {
  SortableContext,
  horizontalListSortingStrategy,
  sortableKeyboardCoordinates,
  useSortable,
} from '@dnd-kit/sortable'
import { ChevronUp, Copy, Pencil, Plus, X } from 'lucide-react'
import { cn } from '@/lib/utils'
import { Button } from '@/components/ui/button'
import { Input } from '@/components/ui/input'
import {
  ContextMenu,
  ContextMenuContent,
  ContextMenuItem,
  ContextMenuSeparator,
  ContextMenuTrigger,
} from '@/components/ui/context-menu'
import { ContextMenuIcon } from '@/components/global/shared/ContextMenuIcon'
import {
  Tooltip,
  TooltipContent,
  TooltipProvider,
  TooltipTrigger,
} from '@/components/ui/tooltip'
import { copyToClipboard } from '@/lib/utils/context-menu'
import {
  MAX_MONGO_SHELL_TAB_TITLE_LENGTH,
  MAX_MONGO_SHELL_TABS,
} from '@/lib/user-prefs-keys'
import {
  getAxisRestrictedDragModifiers,
  sortableAxisTransform,
} from '@/lib/dnd-modifiers'
import { useT } from '@/lib/i18n/translate'
import { useMongoShell, type MongoShellTab } from './MongoShellContext'

const tabDragModifiers = getAxisRestrictedDragModifiers('horizontal')

function SortableTab({
  tab,
  isActive,
  canClose,
}: {
  tab: MongoShellTab
  isActive: boolean
  canClose: boolean
}) {
  const t = useT()
  const { selectTab, closeTab, closeOtherTabs, renameTab, createTab } =
    useMongoShell()
  const [isEditing, setIsEditing] = useState(false)
  const [draftTitle, setDraftTitle] = useState(tab.title)
  const editInputRef = useRef<HTMLInputElement>(null)
  const {
    attributes,
    listeners,
    setNodeRef,
    setActivatorNodeRef,
    transform,
    transition,
    isDragging,
  } = useSortable({
    id: tab.id,
    animateLayoutChanges: () => false,
    transition: null,
  })

  useEffect(() => {
    if (!isEditing) setDraftTitle(tab.title)
  }, [isEditing, tab.title])

  useEffect(() => {
    if (!isEditing) return
    editInputRef.current?.focus()
    editInputRef.current?.select()
  }, [isEditing])

  const startEditing = () => {
    selectTab(tab.id)
    setDraftTitle(tab.title)
    setIsEditing(true)
  }

  const commitEditing = () => {
    const trimmed = draftTitle.trim()
    if (trimmed && trimmed !== tab.title) renameTab(tab.id, trimmed)
    setIsEditing(false)
  }

  return (
    <div
      ref={setNodeRef}
      style={
        isDragging
          ? undefined
          : {
              transform: sortableAxisTransform(transform, 'horizontal'),
              transition,
            }
      }
      data-tab-id={tab.id}
      className={cn('shrink-0', isDragging && 'opacity-0')}
    >
      <ContextMenu>
        <ContextMenuTrigger asChild>
          <div
            className={cn(
              'group relative flex max-w-[220px] items-center rounded-t-md border-x border-t border-b-0 transition-opacity',
              isActive
                ? 'z-[1] h-10 border-border border-b-background bg-background text-foreground shadow-[inset_0_1px_0_0_var(--border)]'
                : 'h-10 border-border/45 text-muted-foreground/70 opacity-85 shadow-[inset_0_1px_0_0_color-mix(in_oklch,var(--border)_40%,transparent)] hover:opacity-100 hover:border-border/65 hover:bg-background/50 hover:text-muted-foreground',
            )}
          >
            <button
              ref={setActivatorNodeRef}
              type="button"
              onClick={() => {
                if (!isEditing) selectTab(tab.id)
              }}
              className={cn(
                'flex h-full min-w-0 flex-1 items-center px-2.5 text-start',
                !isEditing && 'cursor-grab active:cursor-grabbing',
              )}
              title={isEditing ? undefined : tab.title}
              {...(isEditing ? {} : attributes)}
              {...(isEditing ? {} : listeners)}
            >
              {isEditing ? (
                <Input
                  ref={editInputRef}
                  value={draftTitle}
                  maxLength={MAX_MONGO_SHELL_TAB_TITLE_LENGTH}
                  onChange={(event) => setDraftTitle(event.target.value)}
                  onBlur={commitEditing}
                  onKeyDown={(event) => {
                    if (event.key === 'Enter') {
                      event.preventDefault()
                      commitEditing()
                    }
                    if (event.key === 'Escape') {
                      event.preventDefault()
                      setIsEditing(false)
                    }
                  }}
                  onClick={(event) => event.stopPropagation()}
                  onDoubleClick={(event) => event.stopPropagation()}
                  onPointerDown={(event) => event.stopPropagation()}
                  className="h-6 min-h-6 max-h-6 w-full min-w-0 rounded-sm border-0 bg-transparent px-0 py-0 text-[12px] font-medium leading-6 shadow-none outline-none focus-visible:border-0 focus-visible:ring-1 focus-visible:ring-inset focus-visible:ring-ring/50 focus-visible:ring-offset-0"
                  aria-label={t('Rename script tab')}
                />
              ) : (
                <span
                  className="truncate text-[12px] font-medium"
                  onDoubleClick={(event) => {
                    event.stopPropagation()
                    event.preventDefault()
                    startEditing()
                  }}
                >
                  {tab.title}
                </span>
              )}
            </button>
            {canClose ? (
              <button
                type="button"
                onClick={() => closeTab(tab.id)}
                onPointerDown={(event) => event.stopPropagation()}
                className={cn(
                  'me-1 flex h-4 w-4 shrink-0 items-center justify-center rounded-sm text-muted-foreground transition-opacity hover:bg-muted hover:text-foreground',
                  isActive
                    ? 'opacity-70 hover:opacity-100'
                    : 'opacity-0 group-hover:opacity-70 group-hover:hover:opacity-100',
                )}
                aria-label={`${t('Close')} ${tab.title}`}
              >
                <X className="h-3 w-3" />
              </button>
            ) : null}
          </div>
        </ContextMenuTrigger>
        <ContextMenuContent className="w-52">
          <ContextMenuItem onSelect={startEditing}>
            <ContextMenuIcon icon={Pencil} />
            {t('Rename')}
          </ContextMenuItem>
          <ContextMenuItem onSelect={() => createTab(tab.script)}>
            <ContextMenuIcon icon={Copy} />
            {t('Duplicate')}
          </ContextMenuItem>
          <ContextMenuItem
            disabled={!tab.script.trim()}
            onSelect={() => void copyToClipboard('Script', tab.script)}
          >
            <ContextMenuIcon icon={Copy} />
            {t('Copy script')}
          </ContextMenuItem>
          {canClose ? (
            <>
              <ContextMenuSeparator />
              <ContextMenuItem
                onSelect={() => {
                  closeOtherTabs(tab.id)
                }}
              >
                <ContextMenuIcon icon={X} />
                {t('Close other tabs')}
              </ContextMenuItem>
              <ContextMenuItem onSelect={() => closeTab(tab.id)}>
                <ContextMenuIcon icon={X} />
                {t('Close')}
              </ContextMenuItem>
            </>
          ) : null}
        </ContextMenuContent>
      </ContextMenu>
    </div>
  )
}

function TabPreview({
  tab,
  isActive,
}: {
  tab: MongoShellTab
  isActive: boolean
}) {
  return (
    <div
      className={cn(
        'flex h-10 max-w-[220px] items-center rounded-t-md border-x border-b-0 border-border/75 bg-muted/30 px-2.5 text-muted-foreground shadow-[inset_0_1px_0_0_var(--border)] shadow-md',
        isActive &&
          'border-border border-b-background bg-background text-foreground',
      )}
    >
      <span className="truncate text-[12px] font-medium">{tab.title}</span>
    </div>
  )
}

/** The shell's script tabs, styled like the SQL editors' tabs. */
export function MongoShellTabBar({
  headerCollapsed,
  onToggleHeaderCollapsed,
}: {
  headerCollapsed: boolean
  onToggleHeaderCollapsed: () => void
}) {
  const t = useT()
  const { tabs, activeTab, createTab, reorderTabs } = useMongoShell()
  const [dragTabId, setDragTabId] = useState<string | null>(null)
  const tabListRef = useRef<HTMLDivElement>(null)
  const canClose = tabs.length > 1
  const atTabLimit = tabs.length >= MAX_MONGO_SHELL_TABS

  useEffect(() => {
    const frame = requestAnimationFrame(() => {
      tabListRef.current
        ?.querySelector<HTMLElement>(`[data-tab-id="${activeTab.id}"]`)
        ?.scrollIntoView({ block: 'nearest', inline: 'nearest' })
    })
    return () => cancelAnimationFrame(frame)
  }, [activeTab.id, tabs.length])

  const sensors = useSensors(
    useSensor(PointerSensor, { activationConstraint: { distance: 6 } }),
    useSensor(KeyboardSensor, {
      coordinateGetter: sortableKeyboardCoordinates,
    }),
  )

  const handleDragEnd = (event: DragEndEvent) => {
    setDragTabId(null)
    const { active, over } = event
    if (over && active.id !== over.id)
      reorderTabs(String(active.id), String(over.id))
  }

  const dragTab = dragTabId
    ? tabs.find((tab) => tab.id === dragTabId)
    : undefined

  return (
    <div
      className={cn(
        'relative z-20 flex h-10 min-w-0 w-full shrink-0 items-stretch border-b border-border bg-background px-4 sm:px-6',
        headerCollapsed ? 'mt-3 sm:mt-4' : 'mt-2',
      )}
    >
      <div
        ref={tabListRef}
        className="flex min-w-0 flex-1 items-center overflow-x-auto overflow-y-hidden overscroll-x-contain [scrollbar-width:none] [&::-webkit-scrollbar]:hidden"
      >
        <div className="flex min-w-max items-end gap-1.5 pe-1.5">
          <DndContext
            sensors={sensors}
            collisionDetection={closestCenter}
            modifiers={tabDragModifiers}
            onDragStart={(event: DragStartEvent) =>
              setDragTabId(String(event.active.id))
            }
            onDragEnd={handleDragEnd}
            onDragCancel={() => setDragTabId(null)}
          >
            <SortableContext
              items={tabs.map((tab) => tab.id)}
              strategy={horizontalListSortingStrategy}
            >
              <div className="flex min-w-max items-end gap-1.5">
                {tabs.map((tab) => (
                  <SortableTab
                    key={tab.id}
                    tab={tab}
                    isActive={tab.id === activeTab.id}
                    canClose={canClose}
                  />
                ))}
              </div>
            </SortableContext>
            <DragOverlay dropAnimation={null}>
              {dragTab ? (
                <TabPreview
                  tab={dragTab}
                  isActive={dragTab.id === activeTab.id}
                />
              ) : null}
            </DragOverlay>
          </DndContext>
          <Tooltip>
            {/* A disabled button gets no pointer events, so the tooltip
                listens on a wrapper. */}
            <TooltipTrigger asChild>
              <span className="mb-1.5 inline-flex shrink-0">
                <Button
                  type="button"
                  variant="ghost"
                  size="icon"
                  className="h-7 w-7 text-muted-foreground hover:text-foreground"
                  onClick={() => createTab()}
                  disabled={atTabLimit}
                  aria-label={t('New script tab')}
                >
                  <Plus className="h-3 w-3" />
                </Button>
              </span>
            </TooltipTrigger>
            <TooltipContent side="bottom">
              <p>
                {atTabLimit
                  ? t(
                      'You can have up to {count} tabs open. Close one to open another.',
                    ).replace('{count}', String(MAX_MONGO_SHELL_TABS))
                  : t('New script tab')}
              </p>
            </TooltipContent>
          </Tooltip>
        </div>
      </div>
      <div className="relative z-[1] flex shrink-0 items-center bg-background">
        <TooltipProvider delayDuration={0}>
          <Tooltip>
            <TooltipTrigger asChild>
              <Button
                type="button"
                variant="ghost"
                size="icon"
                onClick={onToggleHeaderCollapsed}
                className="h-7 w-7 shrink-0 text-muted-foreground hover:text-foreground"
                aria-label={
                  headerCollapsed ? t('Expand header') : t('Collapse header')
                }
              >
                <ChevronUp
                  className={cn(
                    'h-3 w-3 transition-transform duration-200',
                    headerCollapsed && 'rotate-180',
                  )}
                />
              </Button>
            </TooltipTrigger>
            <TooltipContent side="bottom">
              <p>
                {headerCollapsed ? t('Expand header') : t('Collapse header')}
              </p>
            </TooltipContent>
          </Tooltip>
        </TooltipProvider>
      </div>
    </div>
  )
}

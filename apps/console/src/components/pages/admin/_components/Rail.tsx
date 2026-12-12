import { useEffect, useMemo, useRef, useState } from 'react'
import { keepPreviousData, useQuery } from '@tanstack/react-query'
import { useLocation, useNavigate } from '@tanstack/react-router'
import {
  Boxes,
  Building2,
  Loader2,
  PanelLeft,
  PanelLeftClose,
  Pin,
  PinOff,
  Trash2,
  UserRound,
} from 'lucide-react'
import { Button } from '@/components/ui/button'
import {
  Tooltip,
  TooltipContent,
  TooltipTrigger,
} from '@/components/ui/tooltip'
import {
  adminEntityKey,
  adminEntityLink,
  ADMIN_ENTITY_LABELS,
  useAdminEntities,
  type AdminEntity,
  type AdminEntityKind,
} from '@/lib/admin/entities'
import { organizationBlockState, userBlockState, type BlockState } from '@/lib/admin/blocks'
import { apiNavItemClassName } from '@/lib/api-explorer/nav-styles'
import { useDebouncedValue } from '@/lib/hooks/useDebouncedValue'
import {
  adminSearchQueryOptions,
  isLookupTerm,
} from '@/lib/react-query/hooks/admin'
import { cn } from '@/lib/utils'
import { getPlanDisplayName } from '@/lib/utils/plan-badge'
import { getPlanNameFromTier } from '@/lib/utils/plan-filter'
import { BlockedBadge, useAdminNames } from './Cells'
import { useAdminColumns } from './Columns'
import { useEntityMenu } from './EntityMenu'
import {
  GROUP_LABEL_CLASSNAME,
  NavGroup,
  PANE_HEADER_CLASSNAME,
  PaneSearch,
  PaneTitleRow,
} from './Pane'
import { AdminContextMenu, type AdminMenu } from './RowMenu'

export const ENTITY_ICONS: Record<AdminEntityKind, typeof UserRound> = {
  user: UserRound,
  organization: Building2,
  project: Boxes,
}

const FOCUS_EVENT = 'admin-explorer-focus'

/** Focus the explorer search, once the rail is on screen. */
export function focusAdminSearch() {
  window.setTimeout(() => window.dispatchEvent(new Event(FOCUS_EVENT)), 60)
}

type ResultItem = { group: string; entity: AdminEntity }

function organizationEntity(org: {
  $id: string
  name: string
  billingPlan?: string
  status?: string
}): AdminEntity {
  return {
    kind: 'organization',
    id: org.$id,
    name: org.name || undefined,
    detail: getPlanDisplayName(getPlanNameFromTier(org.billingPlan)),
    blocked: organizationBlockState(org),
  }
}

function userEntity(user: {
  $id: string
  name: string
  email: string
  phone: string
  status?: boolean
}): AdminEntity {
  return {
    kind: 'user',
    id: user.$id,
    name: user.name || user.email || user.phone || undefined,
    detail: user.name ? user.email || user.phone : undefined,
    blocked: userBlockState(user),
  }
}

/**
 * Block state of the pinned and recent entities, which are kept without it:
 * one batched lookup per kind, cached, so the rail never waits on it.
 */
function useListedBlocks(entities: AdminEntity[]) {
  const names = useAdminNames({
    users: entities.filter((e) => e.kind === 'user').map((e) => e.id),
    organizations: entities.filter((e) => e.kind === 'organization').map((e) => e.id),
    projects: entities
      .filter((e) => e.kind === 'project')
      .map((e) => ({ organizationId: e.organizationId, projectId: e.id })),
  })
  return (entity: AdminEntity): BlockState | undefined =>
    entity.kind === 'user'
      ? names.blocked.user(entity.id)
      : entity.kind === 'organization'
        ? names.blocked.organization(entity.id)
        : names.blocked.project(entity.id)
}

/**
 * Explorer column: one search over users, organizations and projects, then
 * the operator's pinned and recent ones. `/` focuses the search; arrows and
 * Enter open a result. Collapses to icons, as the partners clients list does.
 */
export function AdminRail() {
  const navigate = useNavigate()
  const pathname = useLocation({ select: (location) => location.pathname })
  const inputRef = useRef<HTMLInputElement>(null)
  const listRef = useRef<HTMLDivElement>(null)
  const [term, setTerm] = useState('')
  const [activeIndex, setActiveIndex] = useState(0)
  const debounced = useDebouncedValue(term.trim(), 150)
  const { recent, pinned, isPinned, togglePinned, clearRecent } =
    useAdminEntities()
  const { collapsed, setCollapsed } = useAdminColumns()

  useEffect(() => {
    const focus = () => {
      setCollapsed(false)
      window.requestAnimationFrame(() => inputRef.current?.focus())
    }
    window.addEventListener(FOCUS_EVENT, focus)
    return () => window.removeEventListener(FOCUS_EVENT, focus)
  }, [setCollapsed])

  const search = useQuery({
    ...adminSearchQueryOptions(debounced),
    placeholderData: keepPreviousData,
  })

  const items = useMemo((): ResultItem[] => {
    const value = debounced
    if (!value || !search.data) return []
    const results: ResultItem[] = []
    const seen = new Set<string>()
    const push = (group: string, entity: AdminEntity) => {
      const key = adminEntityKey(entity)
      if (seen.has(key)) return
      seen.add(key)
      results.push({ group, entity })
    }
    const { organizationById, userById, organizations, users } = search.data
    if (organizationById) push('Exact match', organizationEntity(organizationById))
    if (userById) push('Exact match', userEntity(userById))
    // An email finds people first; anything else, organizations first.
    const groups = [
      () => organizations.forEach((org) => push('Organizations', organizationEntity(org))),
      () => users.forEach((user) => push('Users', userEntity(user))),
    ]
    if (value.includes('@')) groups.reverse()
    groups.forEach((group) => group())
    if (isLookupTerm(value)) {
      push('Projects', {
        kind: 'project',
        id: value,
        detail: 'Open by project ID',
      })
    }
    return results
  }, [debounced, search.data])

  useEffect(() => setActiveIndex(0), [items])

  useEffect(() => {
    listRef.current
      ?.querySelector(`[data-index="${activeIndex}"]`)
      ?.scrollIntoView({ block: 'nearest' })
  }, [activeIndex])

  const open = (entity: AdminEntity) => {
    void navigate(adminEntityLink(entity))
  }

  const onKeyDown = (event: React.KeyboardEvent<HTMLInputElement>) => {
    if (event.key === 'ArrowDown') {
      event.preventDefault()
      setActiveIndex((index) => Math.min(index + 1, items.length - 1))
    } else if (event.key === 'ArrowUp') {
      event.preventDefault()
      setActiveIndex((index) => Math.max(index - 1, 0))
    } else if (event.key === 'Enter') {
      const item = items[activeIndex]
      if (item) {
        event.preventDefault()
        open(item.entity)
      }
    } else if (event.key === 'Escape') {
      if (term) {
        event.preventDefault()
        setTerm('')
      } else {
        inputRef.current?.blur()
      }
    }
  }

  const searching = term.trim().length > 0
  const pending = searching && (debounced !== term.trim() || search.isFetching)

  const recentOnly = recent.filter((entity) => !isPinned(entity))
  const blockedOf = useListedBlocks([...pinned, ...recentOnly])

  if (collapsed) {
    return (
      <div className="flex h-full min-h-0 flex-col bg-background">
        <div className={cn(PANE_HEADER_CLASSNAME, 'justify-center px-0')}>
          <Tooltip>
            <TooltipTrigger asChild>
              <Button
                size="sm"
                variant="ghost"
                className="h-8 w-8 cursor-pointer px-0"
                onClick={() => setCollapsed(false)}
                aria-label="Expand explorer"
              >
                <PanelLeft className="h-3.5 w-3.5" />
              </Button>
            </TooltipTrigger>
            <TooltipContent side="right">Expand explorer</TooltipContent>
          </Tooltip>
        </div>
        <div className="flex min-h-0 flex-1 flex-col items-center gap-0.5 overflow-y-auto p-1.5">
          {[...pinned, ...recentOnly].map((entity, index) => {
            const Icon = ENTITY_ICONS[entity.kind]
            return (
              <div key={adminEntityKey(entity)} className="w-full">
                {index === pinned.length && pinned.length > 0 ? (
                  <div role="separator" className="mx-auto my-1.5 w-6 border-t border-border" />
                ) : null}
                <Tooltip>
                  <TooltipTrigger asChild>
                    <button
                      type="button"
                      onClick={() => open(entity)}
                      aria-label={entity.name ?? entity.id}
                      className={cn(
                        'flex h-9 w-full cursor-pointer items-center justify-center',
                        apiNavItemClassName(isEntityPath(pathname, entity)),
                        'px-0',
                      )}
                    >
                      <Icon className="h-3.5 w-3.5" />
                    </button>
                  </TooltipTrigger>
                  <TooltipContent side="right">{entity.name ?? entity.id}</TooltipContent>
                </Tooltip>
              </div>
            )
          })}
        </div>
      </div>
    )
  }

  return (
    <div className="flex h-full min-h-0 min-w-0 flex-col bg-background">
      <PaneTitleRow title="Explorer">
        {/* Always in place, shown while searching, so the button beside it
            does not move. */}
        <Loader2
          className={cn(
            'h-3.5 w-3.5 text-muted-foreground',
            pending ? 'animate-spin' : 'invisible',
          )}
          aria-hidden={!pending}
        />
        <Tooltip>
          <TooltipTrigger asChild>
            <Button
              size="sm"
              variant="ghost"
              className="h-8 w-8 cursor-pointer px-0"
              onClick={() => setCollapsed(true)}
              aria-label="Collapse explorer"
            >
              <PanelLeftClose className="h-3.5 w-3.5" />
            </Button>
          </TooltipTrigger>
          <TooltipContent>Collapse explorer</TooltipContent>
        </Tooltip>
      </PaneTitleRow>
      <div className="shrink-0 px-4 py-3">
        <PaneSearch
          inputRef={inputRef}
          value={term}
          onChange={setTerm}
          onKeyDown={onKeyDown}
          placeholder="Name, email or ID"
          className="w-full"
          shortcut="/"
        />
      </div>
      <div className="h-px shrink-0 bg-border" role="separator" aria-hidden />
      <div
        ref={listRef}
        className="min-h-0 flex-1 space-y-4 overflow-y-auto px-4 py-3"
      >
        {searching ? (
          <SearchResults
            items={items}
            activeIndex={activeIndex}
            onHover={setActiveIndex}
            onOpen={open}
            isPending={search.isPending && !search.data}
            term={debounced}
          />
        ) : pinned.length === 0 && recentOnly.length === 0 ? (
          <p className="px-2 py-1 text-[12px] leading-relaxed text-muted-foreground">
            Search for a user, an organization or a project. What you open
            stays here; pin what you come back to.
          </p>
        ) : (
          <>
            {pinned.length > 0 ? (
              <NavGroup label="Pinned">
                {pinned.map((entity) => (
                  <EntityRow
                    key={adminEntityKey(entity)}
                    entity={entity}
                    active={isEntityPath(pathname, entity)}
                    pinned
                    blocked={blockedOf(entity)}
                    onOpen={open}
                    onTogglePin={togglePinned}
                  />
                ))}
              </NavGroup>
            ) : null}
            {recentOnly.length > 0 ? (
              <NavGroup
                label="Recent"
                action={
                  <button
                    type="button"
                    onClick={clearRecent}
                    className="cursor-pointer text-[11px] text-muted-foreground hover:text-foreground"
                  >
                    Clear
                  </button>
                }
              >
                {recentOnly.map((entity) => (
                  <EntityRow
                    key={adminEntityKey(entity)}
                    entity={entity}
                    active={isEntityPath(pathname, entity)}
                    pinned={false}
                    blocked={blockedOf(entity)}
                    onOpen={open}
                    onTogglePin={togglePinned}
                  />
                ))}
              </NavGroup>
            ) : null}
          </>
        )}
      </div>
    </div>
  )
}

function isEntityPath(pathname: string, entity: AdminEntity) {
  const segment =
    entity.kind === 'user'
      ? 'users'
      : entity.kind === 'organization'
        ? 'organizations'
        : 'projects'
  return pathname.startsWith(`/admin/${segment}/${entity.id}`)
}

function SearchResults({
  items,
  activeIndex,
  onHover,
  onOpen,
  isPending,
  term,
}: {
  items: ResultItem[]
  activeIndex: number
  onHover: (index: number) => void
  onOpen: (entity: AdminEntity) => void
  isPending: boolean
  term: string
}) {
  const entityMenu = useEntityMenu()
  if (isPending) {
    return (
      <p className="px-2 py-3 text-[12px] text-muted-foreground">Searching</p>
    )
  }
  if (items.length === 0) {
    return (
      <p className="px-2 py-3 text-[12px] leading-relaxed text-muted-foreground">
        {term ? `Nothing matches “${term}”.` : 'Type to search.'}
      </p>
    )
  }
  let lastGroup = ''
  return (
    <div className="space-y-0.5" role="listbox" aria-label="Search results">
      {items.map((item, index) => {
        const header = item.group !== lastGroup ? item.group : null
        lastGroup = item.group
        const Icon = ENTITY_ICONS[item.entity.kind]
        return (
          <div key={`${item.group}:${adminEntityKey(item.entity)}`}>
            {header ? (
              <p className={cn(GROUP_LABEL_CLASSNAME, 'pb-1.5', index > 0 && 'pt-3')}>
                {header}
              </p>
            ) : null}
            <AdminContextMenu menu={entityMenu(item.entity)}>
            <button
              type="button"
              role="option"
              aria-selected={index === activeIndex}
              data-index={index}
              onMouseMove={() => onHover(index)}
              onClick={() => onOpen(item.entity)}
              className={cn(
                'flex w-full cursor-pointer items-center gap-2.5 text-start',
                apiNavItemClassName(index === activeIndex),
              )}
            >
              <Icon className="h-3.5 w-3.5 shrink-0" />
              <span className="min-w-0 flex-1">
                <span className="flex min-w-0 items-center gap-1.5 text-foreground">
                  <span className="truncate">{item.entity.name ?? item.entity.id}</span>
                  <BlockedBadge state={item.entity.blocked} compact />
                </span>
                <span className="block truncate text-[11px] font-normal text-muted-foreground">
                  {item.entity.detail ?? ADMIN_ENTITY_LABELS[item.entity.kind]}
                  {item.entity.name ? ` · ${item.entity.id}` : ''}
                </span>
              </span>
            </button>
            </AdminContextMenu>
          </div>
        )
      })}
    </div>
  )
}

function EntityRow({
  entity,
  active,
  pinned,
  blocked,
  onOpen,
  onTogglePin,
}: {
  entity: AdminEntity
  active: boolean
  pinned: boolean
  blocked: BlockState | undefined
  onOpen: (entity: AdminEntity) => void
  onTogglePin: (entity: AdminEntity) => void
}) {
  const Icon = ENTITY_ICONS[entity.kind]
  const entityMenu = useEntityMenu()
  const { removeRecent } = useAdminEntities()
  const base = entityMenu(entity)
  const menu: AdminMenu = pinned
    ? base
    : {
        ...base,
        last: [
          { label: 'Remove from recent', icon: Trash2, onSelect: () => removeRecent(entity) },
          ...(base.last ?? []),
        ],
      }
  return (
    <AdminContextMenu menu={menu}>
    <div
      className={cn(
        'group flex h-9 w-full min-w-0 items-center gap-1',
        apiNavItemClassName(active),
        'px-0',
      )}
    >
      <button
        type="button"
        onClick={() => onOpen(entity)}
        title={`${ADMIN_ENTITY_LABELS[entity.kind]} ${entity.id}`}
        className="flex h-9 min-w-0 flex-1 cursor-pointer items-center gap-2.5 ps-2 text-start"
      >
        <Icon className="h-3.5 w-3.5 shrink-0" />
        <span className="min-w-0 flex-1 truncate">{entity.name ?? entity.id}</span>
        <BlockedBadge state={blocked} compact />
      </button>
      <button
        type="button"
        onClick={() => onTogglePin(entity)}
        aria-label={pinned ? 'Unpin' : 'Pin'}
        className={cn(
          'me-1 flex h-7 w-7 shrink-0 cursor-pointer items-center justify-center rounded-md text-muted-foreground opacity-0 transition-opacity hover:text-foreground group-hover:opacity-100',
          pinned && 'opacity-100',
        )}
      >
        {pinned ? <PinOff className="h-3.5 w-3.5" /> : <Pin className="h-3.5 w-3.5" />}
      </button>
    </div>
    </AdminContextMenu>
  )
}

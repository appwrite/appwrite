import { useEffect, useMemo, useRef, useState } from 'react'
import { keepPreviousData, useQuery } from '@tanstack/react-query'
import { useLocation, useNavigate } from '@tanstack/react-router'
import {
  Boxes,
  Building2,
  CreditCard,
  DatabaseZap,
  Gauge,
  Loader2,
  Pin,
  PinOff,
  Receipt,
  ShieldAlert,
  ShieldBan,
  UserRound,
  Wallet,
} from 'lucide-react'
import { useKeyboardShortcut } from '@/hooks/use-keyboard-shortcuts'
import {
  adminEntityKey,
  adminEntityLink,
  ADMIN_ENTITY_LABELS,
  useAdminEntities,
  type AdminEntity,
  type AdminEntityKind,
} from '@/lib/admin/entities'
import { apiNavItemClassName } from '@/lib/api-explorer/nav-styles'
import { useDebouncedValue } from '@/lib/hooks/useDebouncedValue'
import {
  adminQueueCountQueryOptions,
  adminSearchQueryOptions,
  isLookupTerm,
} from '@/lib/react-query/hooks/admin'
import { cn } from '@/lib/utils'
import { getPlanDisplayName } from '@/lib/utils/plan-badge'
import { getPlanNameFromTier } from '@/lib/utils/plan-filter'
import {
  CountChip,
  GROUP_LABEL_CLASSNAME,
  NavGroup,
  NavItem,
  PaneSearch,
  PaneTitleRow,
} from './Pane'

export const ENTITY_ICONS: Record<AdminEntityKind, typeof UserRound> = {
  user: UserRound,
  organization: Building2,
  project: Boxes,
}

const QUEUES = [
  { to: '/admin', label: 'Overview', icon: Gauge },
  { to: '/admin/threats', label: 'Threats', icon: ShieldAlert },
  { to: '/admin/blocks', label: 'Blocks', icon: ShieldBan },
  { to: '/admin/credits', label: 'Credits', icon: Wallet },
  { to: '/admin/invoices', label: 'Invoices', icon: Receipt },
  { to: '/admin/payments', label: 'Payments', icon: CreditCard },
  { to: '/admin/cache', label: 'Cache', icon: DatabaseZap },
] as const

type ResultItem = { group: string; entity: AdminEntity }

function organizationEntity(org: {
  $id: string
  name: string
  billingPlan?: string
}): AdminEntity {
  return {
    kind: 'organization',
    id: org.$id,
    name: org.name || undefined,
    detail: getPlanDisplayName(getPlanNameFromTier(org.billingPlan)),
  }
}

function userEntity(user: {
  $id: string
  name: string
  email: string
  phone: string
}): AdminEntity {
  return {
    kind: 'user',
    id: user.$id,
    name: user.name || user.email || user.phone || undefined,
    detail: user.name ? user.email || user.phone : undefined,
  }
}

/**
 * Explorer column: one search over users, organizations and projects, the
 * operator's queues, and their pinned and recent entities. `/` focuses the
 * search; arrows and Enter open a result.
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

  useKeyboardShortcut('/', () => inputRef.current?.focus())

  const search = useQuery({
    ...adminSearchQueryOptions(debounced),
    placeholderData: keepPreviousData,
  })
  const openThreats = useQuery(
    adminQueueCountQueryOptions('threats', { status: 'open' }),
  )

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

  return (
    <div className="flex h-full min-h-0 min-w-0 flex-col bg-background">
      <PaneTitleRow title="Explorer">
        {pending ? (
          <Loader2 className="h-3.5 w-3.5 animate-spin text-muted-foreground" />
        ) : null}
      </PaneTitleRow>
      <div className="shrink-0 px-4 py-3">
        <PaneSearch
          inputRef={inputRef}
          value={term}
          onChange={setTerm}
          onKeyDown={onKeyDown}
          placeholder="Search users, organizations, IDs"
          className="w-full"
        />
        {!searching ? (
          <p className="mt-2 px-0.5 text-[11px] text-muted-foreground">
            Press <kbd className="rounded border border-border px-1 font-mono">/</kbd> to search by name, email or ID.
          </p>
        ) : null}
      </div>
      <div
        ref={listRef}
        className="min-h-0 flex-1 space-y-4 overflow-y-auto px-4 pb-4"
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
        ) : (
          <>
            <NavGroup label="Queues">
              {QUEUES.map((queue) => (
                <NavItem
                  key={queue.to}
                  icon={queue.icon}
                  label={queue.label}
                  active={
                    queue.to === '/admin'
                      ? pathname === '/admin' || pathname === '/admin/'
                      : pathname.startsWith(queue.to)
                  }
                  onClick={() => void navigate({ to: queue.to })}
                  trailing={
                    queue.to === '/admin/threats' ? (
                      <CountChip value={openThreats.data} />
                    ) : undefined
                  }
                />
              ))}
            </NavGroup>
            {pinned.length > 0 ? (
              <NavGroup label="Pinned">
                {pinned.map((entity) => (
                  <EntityRow
                    key={adminEntityKey(entity)}
                    entity={entity}
                    active={isEntityPath(pathname, entity)}
                    pinned
                    onOpen={open}
                    onTogglePin={togglePinned}
                  />
                ))}
              </NavGroup>
            ) : null}
            {recent.length > 0 ? (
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
                {recent
                  .filter((entity) => !isPinned(entity))
                  .map((entity) => (
                    <EntityRow
                      key={adminEntityKey(entity)}
                      entity={entity}
                      active={isEntityPath(pathname, entity)}
                      pinned={false}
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
                <span className="block truncate text-foreground">
                  {item.entity.name ?? item.entity.id}
                </span>
                <span className="block truncate text-[11px] font-normal text-muted-foreground">
                  {item.entity.detail ?? ADMIN_ENTITY_LABELS[item.entity.kind]}
                  {item.entity.name ? ` · ${item.entity.id}` : ''}
                </span>
              </span>
            </button>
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
  onOpen,
  onTogglePin,
}: {
  entity: AdminEntity
  active: boolean
  pinned: boolean
  onOpen: (entity: AdminEntity) => void
  onTogglePin: (entity: AdminEntity) => void
}) {
  const Icon = ENTITY_ICONS[entity.kind]
  return (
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
  )
}

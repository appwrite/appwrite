import { useCallback, useSyncExternalStore } from 'react'

/** What the Admin explorer opens: a console user, an organization or a project. */
export type AdminEntityKind = 'user' | 'organization' | 'project'

export type AdminEntity = {
  kind: AdminEntityKind
  id: string
  name?: string
  /** Second line in lists: an email, a plan, a region. */
  detail?: string
  /** Projects: the organization that owns it, so its page can load it. */
  organizationId?: string
}

export const ADMIN_ENTITY_LABELS: Record<AdminEntityKind, string> = {
  user: 'User',
  organization: 'Organization',
  project: 'Project',
}

export function adminEntityKey(entity: Pick<AdminEntity, 'kind' | 'id'>) {
  return `${entity.kind}:${entity.id}`
}

/** Route and params of an entity's page. */
export function adminEntityLink(entity: AdminEntity) {
  if (entity.kind === 'user') {
    return { to: '/admin/users/$userId', params: { userId: entity.id } } as const
  }
  if (entity.kind === 'organization') {
    return {
      to: '/admin/organizations/$organizationId',
      params: { organizationId: entity.id },
    } as const
  }
  return {
    to: '/admin/projects/$projectId',
    params: { projectId: entity.id },
    search: entity.organizationId
      ? { organizationId: entity.organizationId }
      : {},
  } as const
}

const RECENT_KEY = 'admin.explorer.recent'
const PINNED_KEY = 'admin.explorer.pinned'
const RECENT_LIMIT = 20
const CHANGED_EVENT = 'admin-explorer-entities-changed'
const EMPTY: AdminEntity[] = []

const snapshots = new Map<string, { raw: string | null; list: AdminEntity[] }>()

function read(key: string): AdminEntity[] {
  if (typeof window === 'undefined') return EMPTY
  let raw: string | null = null
  try {
    raw = window.localStorage.getItem(key)
  } catch {
    return EMPTY
  }
  const cached = snapshots.get(key)
  if (cached && cached.raw === raw) return cached.list
  let list: AdminEntity[] = EMPTY
  try {
    const parsed = raw ? (JSON.parse(raw) as unknown) : []
    if (Array.isArray(parsed)) {
      list = parsed.filter(
        (item): item is AdminEntity =>
          !!item &&
          typeof item === 'object' &&
          typeof (item as AdminEntity).id === 'string' &&
          ['user', 'organization', 'project'].includes(
            (item as AdminEntity).kind,
          ),
      )
    }
  } catch {
    list = EMPTY
  }
  snapshots.set(key, { raw, list })
  return list
}

function write(key: string, list: AdminEntity[]) {
  try {
    window.localStorage.setItem(key, JSON.stringify(list))
  } catch {
    /* private mode */
  }
  window.dispatchEvent(new Event(CHANGED_EVENT))
}

function subscribe(onChange: () => void) {
  const onStorage = (event: StorageEvent) => {
    if (event.key === RECENT_KEY || event.key === PINNED_KEY) onChange()
  }
  window.addEventListener(CHANGED_EVENT, onChange)
  window.addEventListener('storage', onStorage)
  return () => {
    window.removeEventListener(CHANGED_EVENT, onChange)
    window.removeEventListener('storage', onStorage)
  }
}

/** Put an opened entity first in the recents, keeping the best name known. */
export function recordAdminEntity(entity: AdminEntity) {
  if (typeof window === 'undefined' || !entity.id) return
  const key = adminEntityKey(entity)
  const list = read(RECENT_KEY)
  const previous = list.find((item) => adminEntityKey(item) === key)
  const merged: AdminEntity = {
    ...previous,
    ...Object.fromEntries(
      Object.entries(entity).filter(([, value]) => value !== undefined),
    ),
  } as AdminEntity
  if (
    list[0] &&
    adminEntityKey(list[0]) === key &&
    JSON.stringify(list[0]) === JSON.stringify(merged)
  ) {
    return
  }
  write(
    RECENT_KEY,
    [merged, ...list.filter((item) => adminEntityKey(item) !== key)].slice(
      0,
      RECENT_LIMIT,
    ),
  )
  const pinned = read(PINNED_KEY)
  if (pinned.some((item) => adminEntityKey(item) === key)) {
    write(
      PINNED_KEY,
      pinned.map((item) => (adminEntityKey(item) === key ? merged : item)),
    )
  }
}

export function useAdminEntities() {
  const recent = useSyncExternalStore(
    subscribe,
    () => read(RECENT_KEY),
    () => EMPTY,
  )
  const pinned = useSyncExternalStore(
    subscribe,
    () => read(PINNED_KEY),
    () => EMPTY,
  )

  const isPinned = useCallback(
    (entity: Pick<AdminEntity, 'kind' | 'id'>) =>
      pinned.some((item) => adminEntityKey(item) === adminEntityKey(entity)),
    [pinned],
  )

  const togglePinned = useCallback((entity: AdminEntity) => {
    const key = adminEntityKey(entity)
    const list = read(PINNED_KEY)
    write(
      PINNED_KEY,
      list.some((item) => adminEntityKey(item) === key)
        ? list.filter((item) => adminEntityKey(item) !== key)
        : [...list, entity],
    )
  }, [])

  const clearRecent = useCallback(() => write(RECENT_KEY, []), [])

  return { recent, pinned, isPinned, togglePinned, clearRecent }
}

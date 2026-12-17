import { useCallback, useSyncExternalStore } from 'react'
import {
  Activity,
  Boxes,
  Building2,
  CreditCard,
  Globe,
  KeyRound,
  Layers,
  Receipt,
  ShieldAlert,
  ShieldBan,
  UserRound,
  Users,
  Wallet,
} from 'lucide-react'
import { getPlanDisplayName } from '@/lib/utils/plan-badge'
import { getPlanNameFromTier } from '@/lib/utils/plan-filter'
import {
  organizationBlockState,
  projectBlockState,
  userBlockState,
  type BlockState,
} from './blocks'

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
  /** Live block state, for lists; never kept with recent entities. */
  blocked?: BlockState
}

export const ADMIN_ENTITY_LABELS: Record<AdminEntityKind, string> = {
  user: 'User',
  organization: 'Organization',
  project: 'Project',
}

export const ADMIN_ENTITY_ICONS: Record<AdminEntityKind, typeof UserRound> = {
  user: UserRound,
  organization: Building2,
  project: Boxes,
}

/** An organization record as an entity, with its plan and block state. */
export function organizationEntity(org: {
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

/** A console user as an entity: the name, else the email or phone. */
export function userEntity(user: {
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

/** A project record as an entity, with its organization and region. */
export function projectEntity(project: {
  $id: string
  name: string
  teamId: string
  region?: string
  blocks?: { resourceType: string; resourceId?: string; mode?: string }[]
}): AdminEntity {
  return {
    kind: 'project',
    id: project.$id,
    name: project.name || undefined,
    organizationId: project.teamId || undefined,
    detail: project.region?.toUpperCase(),
    blocked: projectBlockState(project.blocks),
  }
}

export function adminEntityKey(entity: Pick<AdminEntity, 'kind' | 'id'>) {
  return `${entity.kind}:${entity.id}`
}

/**
 * Each entity page's sections, in nav order. Row menus list them as the
 * row's tabs.
 */
export const USER_SECTIONS = [
  { id: 'overview', label: 'Overview', icon: UserRound, group: 'User' },
  { id: 'organizations', label: 'Organizations', icon: Building2, group: 'User' },
  { id: 'sessions', label: 'Sessions', icon: KeyRound, group: 'Security' },
  { id: 'blocks', label: 'Blocks', icon: ShieldBan, group: 'Security' },
] as const

export const ORGANIZATION_SECTIONS = [
  { id: 'overview', label: 'Overview', icon: Layers, group: 'Organization' },
  { id: 'projects', label: 'Projects', icon: Boxes, group: 'Organization' },
  { id: 'members', label: 'Members', icon: Users, group: 'Organization' },
  { id: 'domains', label: 'Domains', icon: Globe, group: 'Organization' },
  { id: 'usage', label: 'Usage', icon: Activity, group: 'Billing' },
  { id: 'credits', label: 'Credits', icon: Wallet, group: 'Billing' },
  { id: 'invoices', label: 'Invoices', icon: Receipt, group: 'Billing' },
  { id: 'payments', label: 'Payments', icon: CreditCard, group: 'Billing' },
  { id: 'blocks', label: 'Blocks', icon: ShieldBan, group: 'Trust and safety' },
  { id: 'threats', label: 'Threats', icon: ShieldAlert, group: 'Trust and safety' },
] as const

export const PROJECT_SECTIONS = [
  { id: 'overview', label: 'Overview', icon: Layers, group: 'Project' },
  { id: 'resources', label: 'Resources', icon: Boxes, group: 'Project' },
  { id: 'usage', label: 'Usage', icon: Activity, group: 'Project' },
  { id: 'blocks', label: 'Blocks', icon: ShieldBan, group: 'Trust and safety' },
  { id: 'threats', label: 'Threats', icon: ShieldAlert, group: 'Trust and safety' },
] as const

export const ADMIN_ENTITY_SECTIONS = {
  user: USER_SECTIONS,
  organization: ORGANIZATION_SECTIONS,
  project: PROJECT_SECTIONS,
} as const

/**
 * An entity's page as a path, for what leaves the router: a new tab, the
 * clipboard. `search` adds a section or an action to open.
 */
export function adminEntityPath(
  entity: Pick<AdminEntity, 'kind' | 'id' | 'organizationId'>,
  search: { section?: string; action?: string } = {},
) {
  const base =
    entity.kind === 'user'
      ? '/admin/users/'
      : entity.kind === 'organization'
        ? '/admin/organizations/'
        : '/admin/projects/'
  const query = new URLSearchParams()
  if (entity.kind === 'project' && entity.organizationId) {
    query.set('organizationId', entity.organizationId)
  }
  if (search.section && search.section !== 'overview') {
    query.set('section', search.section)
  }
  if (search.action) query.set('action', search.action)
  const rest = query.toString()
  return `${base}${encodeURIComponent(entity.id)}${rest ? `?${rest}` : ''}`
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
      Object.entries(entity).filter(([key, value]) => value !== undefined && key !== 'blocked'),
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
        : [...list, { ...entity, blocked: undefined }],
    )
  }, [])

  const clearRecent = useCallback(() => write(RECENT_KEY, []), [])

  const removeRecent = useCallback((entity: Pick<AdminEntity, 'kind' | 'id'>) => {
    const key = adminEntityKey(entity)
    write(
      RECENT_KEY,
      read(RECENT_KEY).filter((item) => adminEntityKey(item) !== key),
    )
  }, [])

  return { recent, pinned, isPinned, togglePinned, clearRecent, removeRecent }
}

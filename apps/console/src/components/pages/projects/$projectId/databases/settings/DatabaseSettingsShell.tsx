import { useMemo } from 'react'
import { useQuery } from '@tanstack/react-query'
import {
  Outlet,
  useLocation,
  useNavigate,
  useParams,
} from '@tanstack/react-router'
import { SettingsLayoutShell } from '@/components/global/shared/settings-search/SettingsLayoutShell'
import { DATABASE_SETTINGS_CARD_INDEX } from '@/lib/settings-search/database-settings-cards'
import { useT } from '@/lib/i18n/translate'
import {
  type DatabaseSettingsNavItem,
  type DatabaseSettingsPathSuffix,
  visibleDatabaseSettingsCards,
  visibleDatabaseSettingsNav,
} from './nav'
import {
  dedicatedDatabaseByIdQueryOptions,
  useProjectDatabase,
} from '@/lib/react-query/hooks'
import {
  canConfigureDedicatedReplication,
  hasDedicatedSpecification,
} from '@/lib/databases/database-compute'
import {
  isCloudDedicatedDatabasesEnabled,
  isDatabaseRouteKind,
  type DatabaseRouteKind,
} from '@/lib/database-routes'
import { useConsoleProfile } from '@/hooks/use-console-profile'

type DatabaseSettingsPath =
  | '/projects/$projectId/databases/$dbKind/$databaseId/settings'
  | '/projects/$projectId/databases/$dbKind/$databaseId/settings/specification'
  | '/projects/$projectId/databases/$dbKind/$databaseId/settings/replication'
  | '/projects/$projectId/databases/$dbKind/$databaseId/settings/pitr'
  | '/projects/$projectId/databases/$dbKind/$databaseId/settings/security'

const DATABASE_SETTINGS_TO: Record<
  DatabaseSettingsPathSuffix,
  DatabaseSettingsPath
> = {
  '': '/projects/$projectId/databases/$dbKind/$databaseId/settings',
  specification:
    '/projects/$projectId/databases/$dbKind/$databaseId/settings/specification',
  replication:
    '/projects/$projectId/databases/$dbKind/$databaseId/settings/replication',
  pitr: '/projects/$projectId/databases/$dbKind/$databaseId/settings/pitr',
  security:
    '/projects/$projectId/databases/$dbKind/$databaseId/settings/security',
}

function useActiveSettingsSection(pathname: string): string {
  return useMemo(() => {
    const parts = pathname.split('/').filter(Boolean)
    const i = parts.indexOf('settings')
    const next = i >= 0 ? parts[i + 1] : undefined
    if (!next) return 'general'
    if (['specification', 'replication', 'pitr', 'security'].includes(next)) {
      return next
    }
    return 'general'
  }, [pathname])
}

function toForItem(
  pathSuffix: DatabaseSettingsPathSuffix,
): DatabaseSettingsPath {
  return DATABASE_SETTINGS_TO[pathSuffix]
}

export function DatabaseSettingsShell() {
  const t = useT()
  const location = useLocation()
  const navigate = useNavigate()
  const {
    projectId,
    dbKind: rawDbKind,
    databaseId,
  } = useParams({
    strict: false,
  })
  const dbKind = (
    isDatabaseRouteKind(rawDbKind ?? '') ? rawDbKind : 'tablesdb'
  ) as DatabaseRouteKind
  const activeSection = useActiveSettingsSection(location.pathname)

  const { database: productDatabase } = useProjectDatabase(
    projectId,
    databaseId,
    dbKind,
  )
  const { data: dedicated } = useQuery(
    dedicatedDatabaseByIdQueryOptions(projectId, databaseId, {
      type: 'product',
      dbKind,
    }),
  )

  const showReplication = canConfigureDedicatedReplication(
    {
      $id: productDatabase?.$id,
      name: productDatabase?.name,
      databaseType: dbKind,
      status: (productDatabase as { status?: string | null } | null)?.status,
      replicas: (productDatabase as { replicas?: number | null } | null)
        ?.replicas,
      specification: (
        productDatabase as { specification?: string | null } | null
      )?.specification,
    },
    dedicated,
  )

  const params = useMemo(
    () => ({ projectId: projectId!, dbKind: dbKind!, databaseId: databaseId! }),
    [projectId, dbKind, databaseId],
  )

  const { features } = useConsoleProfile()
  const showSpecification = features.databaseSpecifications
  const showReplicationSection =
    isCloudDedicatedDatabasesEnabled() && showReplication
  const showPitr =
    isCloudDedicatedDatabasesEnabled() &&
    hasDedicatedSpecification(
      (productDatabase as { specification?: string | null } | null)
        ?.specification,
    )

  const visibleNav = useMemo(
    () =>
      visibleDatabaseSettingsNav({
        showSpecification,
        showReplication: showReplicationSection,
        showPitr,
      }),
    [showSpecification, showReplicationSection, showPitr],
  )

  const cardIndex = useMemo(
    () =>
      visibleDatabaseSettingsCards(DATABASE_SETTINGS_CARD_INDEX, {
        showSpecification,
        showReplication: showReplicationSection,
        showPitr,
      }),
    [showSpecification, showReplicationSection, showPitr],
  )

  const layoutNavItems = useMemo(
    () =>
      visibleNav.map((item: DatabaseSettingsNavItem) => ({
        id: item.id,
        label: t(item.label),
        icon: item.icon,
        keywords: item.keywords,
        to: toForItem(item.pathSuffix),
        params,
      })),
    [params, t, visibleNav],
  )

  return (
    <SettingsLayoutShell
      navItems={layoutNavItems}
      activeSectionId={activeSection}
      cardIndex={cardIndex}
      onNavigateToSection={(sectionId) => {
        const item = visibleNav.find((n) => n.id === sectionId)
        if (!item) return
        navigate({
          to: toForItem(item.pathSuffix),
          params,
        })
      }}
    >
      <Outlet />
    </SettingsLayoutShell>
  )
}

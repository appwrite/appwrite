import { useMemo } from 'react'
import {
  Outlet,
  useLocation,
  useNavigate,
  useParams,
} from '@tanstack/react-router'
import { SettingsLayoutShell } from '@/components/global/shared/settings-search/SettingsLayoutShell'
import { useConsoleProfile } from '@/hooks/use-console-profile'
import { useT } from '@/lib/i18n/translate'
import { DEDICATED_DB_SAFEGUARD_SETTINGS_SECTION } from '@/lib/databases/dedicated-database-safeguards'
import { useMongoDatabase } from '@/lib/react-query/hooks'
import { DedicatedDatabaseSafeguardWarningIcon } from '../../_components/DedicatedDatabaseSafeguardWarningIcon'
import { useDedicatedDatabaseSafeguards } from '../../_components/useDedicatedDatabaseSafeguards'
import { MONGO_DATABASE_SETTINGS_CARD_INDEX } from './cards'
import {
  MONGO_DATABASE_SETTINGS_NAV,
  type MongoDatabaseSettingsNavItem,
  type MongoDatabaseSettingsPathSuffix,
} from './nav'

type MongoSettingsPath =
  | '/projects/$projectId/databases/mongo/$databaseId/settings'
  | '/projects/$projectId/databases/mongo/$databaseId/settings/compute'
  | '/projects/$projectId/databases/mongo/$databaseId/settings/replication'
  | '/projects/$projectId/databases/mongo/$databaseId/settings/network'
  | '/projects/$projectId/databases/mongo/$databaseId/settings/pitr'
  | '/projects/$projectId/databases/mongo/$databaseId/settings/storage'
  | '/projects/$projectId/databases/mongo/$databaseId/settings/maintenance'

const MONGO_SETTINGS_TO: Record<
  MongoDatabaseSettingsPathSuffix,
  MongoSettingsPath
> = {
  '': '/projects/$projectId/databases/mongo/$databaseId/settings',
  compute: '/projects/$projectId/databases/mongo/$databaseId/settings/compute',
  replication:
    '/projects/$projectId/databases/mongo/$databaseId/settings/replication',
  network: '/projects/$projectId/databases/mongo/$databaseId/settings/network',
  pitr: '/projects/$projectId/databases/mongo/$databaseId/settings/pitr',
  storage: '/projects/$projectId/databases/mongo/$databaseId/settings/storage',
  maintenance:
    '/projects/$projectId/databases/mongo/$databaseId/settings/maintenance',
}

const SECTION_IDS = new Set(
  MONGO_DATABASE_SETTINGS_NAV.map((item) => item.id).filter(
    (id) => id !== 'general',
  ),
)

function useActiveSettingsSection(pathname: string): string {
  return useMemo(() => {
    const parts = pathname.split('/').filter(Boolean)
    const index = parts.indexOf('settings')
    const next = index >= 0 ? parts[index + 1] : undefined
    return next && SECTION_IDS.has(next) ? next : 'general'
  }, [pathname])
}

export function MongoDatabaseSettingsShell() {
  const t = useT()
  const location = useLocation()
  const navigate = useNavigate()
  const { projectId, databaseId } = useParams({ strict: false })
  const { features } = useConsoleProfile()
  const activeSection = useActiveSettingsSection(location.pathname)
  const { database } = useMongoDatabase(projectId!, databaseId!)
  const { gaps } = useDedicatedDatabaseSafeguards({
    projectId: projectId!,
    databaseId: databaseId!,
    database,
    engine: 'mongodb',
  })

  const navItems = useMemo(
    () =>
      MONGO_DATABASE_SETTINGS_NAV.filter(
        (item) => item.id !== 'pitr' || features.databaseBackups,
      ),
    [features.databaseBackups],
  )

  const params = useMemo(
    () => ({ projectId: projectId!, databaseId: databaseId! }),
    [projectId, databaseId],
  )

  const layoutNavItems = useMemo(
    () =>
      navItems.map((item: MongoDatabaseSettingsNavItem) => ({
        id: item.id,
        label: t(item.label),
        icon: item.icon,
        keywords: item.keywords,
        to: MONGO_SETTINGS_TO[item.pathSuffix],
        params,
        // Replication and PITR carry the banner's warning while they are off.
        endAdornment: (
          <DedicatedDatabaseSafeguardWarningIcon
            gaps={gaps.filter(
              (gap) => DEDICATED_DB_SAFEGUARD_SETTINGS_SECTION[gap] === item.id,
            )}
          />
        ),
      })),
    [navItems, params, t, gaps],
  )

  return (
    <SettingsLayoutShell
      navItems={layoutNavItems}
      activeSectionId={activeSection}
      cardIndex={MONGO_DATABASE_SETTINGS_CARD_INDEX}
      onNavigateToSection={(sectionId) => {
        const item = navItems.find((entry) => entry.id === sectionId)
        if (!item) return
        navigate({ to: MONGO_SETTINGS_TO[item.pathSuffix], params })
      }}
    >
      <Outlet />
    </SettingsLayoutShell>
  )
}

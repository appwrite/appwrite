import { Activity, Archive, Cable, KeyRound, Settings } from 'lucide-react'
import { cn } from '@/lib/utils'
import {
  SECONDARY_SIDEBAR_NAV_LINK_GRID_CLASS,
  SECONDARY_SIDEBAR_NAV_LINK_LABEL_CLASS,
  secondarySidebarNavLinkClassName,
} from '@/lib/layout/secondary-sidebar-nav'
import { mongoNav, type MongoDatabaseTab } from '@/lib/mongo-database-routes'
import { canCreateDatabase } from '@/lib/console-access-checks'
import { useConsoleProfile } from '@/hooks/use-console-profile'
import {
  useMongoDatabase,
  useOrganizationScopes,
  useProject,
} from '@/lib/react-query/hooks'
import {
  DEDICATED_DATABASE_PROVISIONING_RESTRICTED_MESSAGE,
  isDedicatedDatabaseProvisioning,
} from '@/lib/databases/dedicated-database-status'
import { DEDICATED_DB_SAFEGUARD_SETTINGS_SECTION } from '@/lib/databases/dedicated-database-safeguards'
import { useMongoConnectDialog } from './_components/MongoConnectDialogContext'
import { DatabaseSidebarComputeSpec } from '../_components/DatabaseSidebarComputeSpec'
import { DatabaseAdminNavSection } from '../_components/DatabaseAdminNavSection'
import { DatabaseSidebarNavItem } from '../_components/DatabaseSidebarNavItem'
import { DedicatedDatabaseSafeguardWarningIcon } from '../_components/DedicatedDatabaseSafeguardWarningIcon'
import { useDedicatedDatabaseSafeguards } from '../_components/useDedicatedDatabaseSafeguards'
import { useT } from '@/lib/i18n/translate'
import { MONGO_OPERATIONS_AVAILABLE } from '@/lib/mongo/commands'

type MongoDatabaseNavProps = {
  projectId: string
  databaseId: string
  activeTab?: MongoDatabaseTab
}

const navLinkClass = (active: boolean) =>
  cn(
    secondarySidebarNavLinkClassName(active, 'transition-colors duration-150'),
    SECONDARY_SIDEBAR_NAV_LINK_GRID_CLASS,
  )

export function MongoDatabaseNav({
  projectId,
  databaseId,
  activeTab,
}: MongoDatabaseNavProps) {
  const t = useT()
  const { features } = useConsoleProfile()
  const { project } = useProject(projectId)
  const { access } = useOrganizationScopes(project?.teamId)
  const { database } = useMongoDatabase(projectId, databaseId)
  const connectDialog = useMongoConnectDialog()
  const nav = mongoNav({ projectId, databaseId })
  const provisioning = isDedicatedDatabaseProvisioning(database?.status)

  const showSettings = canCreateDatabase(access, features)
  // The same gaps the "not fully protected" banner lists, on the item that fixes each.
  const { gaps } = useDedicatedDatabaseSafeguards({
    projectId,
    databaseId,
    database,
    engine: 'mongodb',
  })
  const settingsGaps = gaps.filter(
    (gap) => DEDICATED_DB_SAFEGUARD_SETTINGS_SECTION[gap] !== null,
  )
  const backupsGaps = gaps.filter((gap) => gap === 'backups')

  return (
    <div className="flex shrink-0 flex-col border-t border-border bg-background px-2.5 pt-2 pb-2 has-[*[data-sidebar-spec]]:gap-2 has-[*[data-sidebar-spec]]:pb-0">
      <DatabaseAdminNavSection>
        {connectDialog ? (
          <DatabaseSidebarNavItem
            disabled={provisioning}
            disabledTooltip={DEDICATED_DATABASE_PROVISIONING_RESTRICTED_MESSAGE}
            className={cn(
              navLinkClass(false),
              !provisioning && 'cursor-pointer',
            )}
            onClick={connectDialog.openConnect}
          >
            <KeyRound className="h-3.5 w-3.5 shrink-0" />
            <span className={SECONDARY_SIDEBAR_NAV_LINK_LABEL_CLASS}>
              {t('Credentials')}
            </span>
          </DatabaseSidebarNavItem>
        ) : null}
        {features.usageStats ? (
          <DatabaseSidebarNavItem
            disabled={provisioning}
            disabledTooltip={DEDICATED_DATABASE_PROVISIONING_RESTRICTED_MESSAGE}
            className={navLinkClass(activeTab === 'monitor')}
            {...nav.monitor()}
          >
            <Activity className="h-3.5 w-3.5 shrink-0" />
            <span className={SECONDARY_SIDEBAR_NAV_LINK_LABEL_CLASS}>
              {t('Monitor')}
            </span>
          </DatabaseSidebarNavItem>
        ) : null}
        {MONGO_OPERATIONS_AVAILABLE ? (
          <DatabaseSidebarNavItem
            disabled={provisioning}
            disabledTooltip={DEDICATED_DATABASE_PROVISIONING_RESTRICTED_MESSAGE}
            className={navLinkClass(activeTab === 'connections')}
            {...nav.connections()}
          >
            <Cable className="h-3.5 w-3.5 shrink-0" />
            <span className={SECONDARY_SIDEBAR_NAV_LINK_LABEL_CLASS}>
              {t('Connections')}
            </span>
          </DatabaseSidebarNavItem>
        ) : null}
        {features.databaseBackups ? (
          <DatabaseSidebarNavItem
            disabled={provisioning}
            disabledTooltip={DEDICATED_DATABASE_PROVISIONING_RESTRICTED_MESSAGE}
            className={navLinkClass(activeTab === 'backups')}
            {...nav.backups()}
          >
            <Archive className="h-3.5 w-3.5 shrink-0" />
            <span className={SECONDARY_SIDEBAR_NAV_LINK_LABEL_CLASS}>
              {t('Backups')}
            </span>
            <DedicatedDatabaseSafeguardWarningIcon gaps={backupsGaps} />
          </DatabaseSidebarNavItem>
        ) : null}
        {showSettings ? (
          <DatabaseSidebarNavItem
            disabled={provisioning}
            disabledTooltip={DEDICATED_DATABASE_PROVISIONING_RESTRICTED_MESSAGE}
            className={navLinkClass(activeTab === 'settings')}
            {...nav.settings()}
          >
            <Settings className="h-3.5 w-3.5 shrink-0" />
            <span className={SECONDARY_SIDEBAR_NAV_LINK_LABEL_CLASS}>
              {t('Settings')}
            </span>
            <DedicatedDatabaseSafeguardWarningIcon gaps={settingsGaps} />
          </DatabaseSidebarNavItem>
        ) : null}
      </DatabaseAdminNavSection>
      <DatabaseSidebarComputeSpec
        projectId={projectId}
        databaseId={databaseId}
        mode="mongo"
        variant="footer"
      />
    </div>
  )
}

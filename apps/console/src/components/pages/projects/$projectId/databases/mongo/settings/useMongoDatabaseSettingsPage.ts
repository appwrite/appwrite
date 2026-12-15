import { useParams } from '@tanstack/react-router'
import { canCreateDatabase } from '@/lib/console-access-checks'
import { useConsoleProfile } from '@/hooks/use-console-profile'
import {
  useMongoDatabase,
  useOrganizationScopes,
  useProject,
} from '@/lib/react-query/hooks'
import { useDatabaseAdminOperationsAccess } from '../../_components/DatabaseOperationsLockContext'

export function useMongoDatabaseSettingsPage() {
  const { projectId, databaseId } = useParams({ strict: false }) as {
    projectId: string
    databaseId: string
  }
  const { features } = useConsoleProfile()
  const { project } = useProject(projectId)
  const { access } = useOrganizationScopes(project?.teamId)
  const { database, isLoading } = useMongoDatabase(projectId, databaseId)
  const { canWrite, writeTooltip } = useDatabaseAdminOperationsAccess()

  return {
    projectId,
    databaseId,
    database,
    canWrite,
    /** Why settings are read-only: no permission, or the operations lock. */
    writeReason: writeTooltip,
    isLoading,
    permissionCanWrite: canCreateDatabase(access, features),
  }
}

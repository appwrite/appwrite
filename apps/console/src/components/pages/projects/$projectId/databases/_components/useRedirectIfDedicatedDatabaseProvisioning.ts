import { useEffect } from 'react'
import { useLocation, useNavigate, useRouter } from '@tanstack/react-router'
import { shouldRedirectDedicatedDatabaseProvisioning } from '@/lib/databases/dedicated-database-provisioning-access'

type DatabaseHome =
  | {
      to: '/projects/$projectId/databases/$dbKind/$databaseId'
      params: { projectId: string; databaseId: string; dbKind: string }
    }
  | {
      to:
        | '/projects/$projectId/databases/mysql/$databaseId/sql'
        | '/projects/$projectId/databases/postgres/$databaseId/sql'
        | '/projects/$projectId/databases/mongo/$databaseId/shell'
      params: { projectId: string; databaseId: string }
    }

export function useRedirectIfDedicatedDatabaseProvisioning(
  status: string | null | undefined,
  home: DatabaseHome,
) {
  const { pathname } = useLocation()
  const navigate = useNavigate()
  const fallback = useRouter().buildLocation(home).pathname

  useEffect(() => {
    if (!shouldRedirectDedicatedDatabaseProvisioning(status, pathname)) return
    void navigate({ to: fallback, replace: true })
  }, [fallback, navigate, pathname, status])
}

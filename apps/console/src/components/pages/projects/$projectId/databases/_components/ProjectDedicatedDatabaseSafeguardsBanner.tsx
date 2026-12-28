import { useMemo } from 'react'
import { Link } from '@tanstack/react-router'
import { ShieldAlert, X } from 'lucide-react'
import { Alert, AlertDescription, AlertTitle } from '@/components/ui/alert'
import { Button } from '@/components/ui/button'
import { useAuth } from '@/components/global/auth/RequireAuth'
import { dedicatedDatabaseHomeLink } from '@/lib/database-routes'
import { planSupportsDedicatedDatabases } from '@/lib/databases/dedicated-database-plan'
import {
  listUnprotectedDedicatedDatabases,
  projectDedicatedDatabaseSafeguardsBannerId,
} from '@/lib/databases/dedicated-database-safeguards'
import { useT } from '@/lib/i18n/translate'
import {
  useDismissConsoleBanner,
  useOrganizationPlan,
  useProject,
  useProjectDedicatedDatabases,
} from '@/lib/react-query/hooks'
import { isConsoleBannerDismissed, type UserPrefs } from '@/lib/user-prefs-keys'

/** Databases named in the banner; the rest are counted. */
const NAMED_DATABASES = 3

type ProjectDedicatedDatabaseSafeguardsBannerProps = {
  projectId: string
}

/**
 * Names the project's PostgreSQL and MySQL databases that have no replicas or
 * no PITR, each linking to the database, where its own banner fixes it.
 */
export function ProjectDedicatedDatabaseSafeguardsBanner({
  projectId,
}: ProjectDedicatedDatabaseSafeguardsBannerProps) {
  const t = useT()
  const { account } = useAuth()
  const { project } = useProject(projectId)
  const { plan } = useOrganizationPlan(project?.teamId)
  const dismissBanner = useDismissConsoleBanner()
  const bannerId = projectDedicatedDatabaseSafeguardsBannerId(projectId)
  const dismissed = isConsoleBannerDismissed(
    (account as { prefs?: UserPrefs } | null | undefined)?.prefs,
    bannerId,
  )
  const { databases } = useProjectDedicatedDatabases(projectId)
  const unprotected = useMemo(
    () => listUnprotectedDedicatedDatabases(databases),
    [databases],
  )

  if (
    dismissed ||
    unprotected.length === 0 ||
    planSupportsDedicatedDatabases(plan) !== true
  ) {
    return null
  }

  const named = unprotected.slice(0, NAMED_DATABASES)
  const more = unprotected.length - named.length

  return (
    <div className="border-b border-border bg-amber-500/5">
      <div className="mx-auto w-full max-w-7xl px-4 py-3 sm:px-6">
        <Alert variant="default" className="border-amber-500/30 bg-transparent">
          <ShieldAlert className="h-4 w-4 text-amber-500" />
          <div className="flex flex-1 items-start justify-between gap-4">
            <div className="min-w-0 flex-1">
              <AlertTitle className="text-[13px] font-medium text-amber-600 dark:text-amber-400">
                {t('Some dedicated databases are not fully protected')}
              </AlertTitle>
              <AlertDescription className="text-[12px] text-amber-600/80 dark:text-amber-400/80">
                <p>
                  {t(
                    'They have no read replicas or no point-in-time recovery. Open a database to add them.',
                  )}
                </p>
                <p className="mt-1 flex flex-wrap items-center gap-x-2 gap-y-1">
                  {named.map((database) => {
                    const link = dedicatedDatabaseHomeLink(projectId, database)
                    return link ? (
                      <Link
                        key={database.$id}
                        to={link.to}
                        params={link.params}
                        className="font-medium underline hover:no-underline"
                      >
                        {database.name}
                      </Link>
                    ) : (
                      <span key={database.$id} className="font-medium">
                        {database.name}
                      </span>
                    )
                  })}
                  {more > 0 ? (
                    <span className="tabular-nums">+{more}</span>
                  ) : null}
                </p>
              </AlertDescription>
            </div>
            <Button
              type="button"
              variant="ghost"
              size="icon"
              className="size-8 shrink-0 text-amber-600 hover:bg-amber-500/10 hover:text-amber-700 dark:text-amber-400 dark:hover:text-amber-300"
              onClick={() => dismissBanner.mutate(bannerId)}
              disabled={dismissBanner.isPending}
              aria-label={t('Dismiss banner')}
            >
              <X className="size-4" />
            </Button>
          </div>
        </Alert>
      </div>
    </div>
  )
}

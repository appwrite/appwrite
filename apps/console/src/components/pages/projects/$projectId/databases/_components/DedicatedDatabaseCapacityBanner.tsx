import { Link } from '@tanstack/react-router'
import { Gauge, X } from 'lucide-react'
import {
  HeaderAlertBar,
  headerAlertGhostButtonClass,
  headerAlertOutlineButtonClass,
} from '@/components/global/shared/HeaderAlertBar'
import { useAuth } from '@/components/global/auth/RequireAuth'
import { useConsoleProfile } from '@/hooks/use-console-profile'
import {
  dedicatedDatabaseCapacityBannerId,
  DEDICATED_DB_CAPACITY_DESCRIPTIONS,
} from '@/lib/databases/dedicated-database-capacity'
import { useT } from '@/lib/i18n/translate'
import { mysqlNav } from '@/lib/mysql-database-routes'
import { postgresNav } from '@/lib/postgres-database-routes'
import { useDismissConsoleBanner } from '@/lib/react-query/hooks'
import { isConsoleBannerDismissed, type UserPrefs } from '@/lib/user-prefs-keys'
import { cn } from '@/lib/utils'
import { useDedicatedDatabaseCapacity } from './useDedicatedDatabaseCapacity'

type DedicatedDatabaseCapacityBannerProps = {
  projectId: string
  databaseId: string
  database: {
    status?: string | null
    replicas?: number | null
    cpu?: number | null
    specification?: string | null
  }
  engine: 'postgresql' | 'mysql'
}

/**
 * Prompts a compute upgrade on a ready PostgreSQL or MySQL database whose CPU
 * or connections ran close to the tier's limits over the last 24 hours, or a
 * plan upgrade when it is already on the plan's largest tier. Shown on every
 * screen of the database until dismissed.
 */
export function DedicatedDatabaseCapacityBanner({
  projectId,
  databaseId,
  database,
  engine,
}: DedicatedDatabaseCapacityBannerProps) {
  const t = useT()
  const { account } = useAuth()
  const { features } = useConsoleProfile()
  const dismissBanner = useDismissConsoleBanner()

  const { signals, upgrade, organizationId } = useDedicatedDatabaseCapacity({
    projectId,
    databaseId,
    database,
    engine,
  })
  const bannerId = dedicatedDatabaseCapacityBannerId(databaseId, signals)
  const dismissed = isConsoleBannerDismissed(
    (account as { prefs?: UserPrefs } | null | undefined)?.prefs,
    bannerId,
  )
  if (signals.length === 0 || dismissed) return null

  const nav =
    engine === 'postgresql'
      ? postgresNav({ projectId, databaseId })
      : mysqlNav({ projectId, databaseId })
  const actionClass = headerAlertOutlineButtonClass('warning')

  return (
    <HeaderAlertBar
      variant="warning"
      icon={Gauge}
      className="shrink-0"
      role="region"
      aria-label={t('Database capacity')}
      action={
        <div className="flex flex-wrap items-center gap-2">
          {upgrade === 'compute' ? (
            <Link {...nav.computeSettings()} className={actionClass}>
              {t('Upgrade compute')}
            </Link>
          ) : null}
          {upgrade === 'plan' && features.billing && organizationId ? (
            <Link
              to="/upgrade"
              search={{ orgId: organizationId }}
              className={actionClass}
            >
              {t('Upgrade plan')}
            </Link>
          ) : null}
          {/* Pinned to the corner on phones, where the actions wrap and
              would leave the dismiss button on a row of its own. */}
          <button
            type="button"
            className={cn(
              headerAlertGhostButtonClass('warning'),
              'absolute end-2 top-2 px-2 sm:static sm:px-3',
            )}
            disabled={dismissBanner.isPending}
            aria-label={t('Dismiss banner')}
            onClick={() => dismissBanner.mutate(bannerId)}
          >
            <X className="size-4" />
          </button>
        </div>
      }
    >
      <p className="pe-8 font-semibold sm:pe-0">
        {upgrade === 'plan'
          ? t(
              'This database has outgrown the largest compute tier on your plan',
            )
          : t('This database is running out of compute')}
      </p>
      <p className="mt-1 font-normal text-[12px] opacity-90">
        {signals
          .map((signal) => t(DEDICATED_DB_CAPACITY_DESCRIPTIONS[signal]))
          .join(' ')}
      </p>
    </HeaderAlertBar>
  )
}

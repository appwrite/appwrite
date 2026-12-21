import { Link } from '@tanstack/react-router'
import type { Models } from '@appwrite.io/console'
import { AppwriteMarkIcon } from '@/components/global/shared/AppwriteMarkIcon'
import { DateTooltip } from '@/components/global/shared/DateTooltip'
import { HostnameFaviconIcon } from '@/components/global/shared/HostnameFaviconIcon'
import { useNow } from '@/hooks/use-now'
import { getRegistrantVerification } from '@/lib/domains/registrant-verification'
import {
  getDomainTransferStatusLabel,
  isDomainTransferInProgress,
} from '@/lib/domains/transfer-status'
import { formatLocalizedDate } from '@/lib/i18n/date-format'
import { useT } from '@/lib/i18n/translate'
import { cn } from '@/lib/utils'
import { DomainContextMenu } from './DomainContextMenu'

const DAY = 24 * 60 * 60 * 1000

/** A registration this close to expiry, with auto renewal off, is called out. */
const EXPIRY_WARNING_DAYS = 30

/**
 * Widths shared by the header and every row so the columns line up. Container
 * queries follow the content width, like the resource grids. Expiry carries
 * the renewal warnings, so it is the last column to go.
 */
const COLUMN_CLASSNAMES = {
  registrar: 'hidden w-32 shrink-0 @[900px]:block',
  expires: 'hidden w-40 shrink-0 @[560px]:block',
  added: 'hidden w-28 shrink-0 text-end @[720px]:block',
} as const

type DomainState =
  | 'transfer'
  | 'unverified'
  | 'overdue'
  | 'active'
  | 'external'
  | 'pending'

function domainState(domain: Models.Domain, now: number): DomainState {
  if (isDomainTransferInProgress(domain)) return 'transfer'
  const verification = getRegistrantVerification(domain, now)
  if (verification) return verification.overdue ? 'overdue' : 'unverified'
  if (domain.nameservers?.toLowerCase() === 'appwrite') return 'active'
  return domain.transferStatus === 'completed' ? 'external' : 'pending'
}

const STATE_DOT_CLASSNAMES: Record<DomainState, string> = {
  transfer: 'bg-blue-500',
  unverified: 'bg-amber-500',
  overdue: 'bg-red-500',
  active: 'bg-emerald-500',
  external: 'bg-muted-foreground',
  pending: 'bg-amber-500',
}

/** The organization's domains as one list: name and DNS state, registrar, renewal, age. */
export function DomainsList({
  orgId,
  domains,
}: {
  orgId: string
  domains: Models.Domain[]
}) {
  const t = useT()
  const now = useNow(60_000)

  return (
    <section className="overflow-hidden rounded-xl border border-border bg-card/50">
      <div
        aria-hidden
        className="hidden items-center gap-4 border-b border-border px-5 py-2.5 text-[12px] font-medium text-muted-foreground @[560px]:flex"
      >
        <span className="min-w-0 flex-1">{t('Domain')}</span>
        <span className={COLUMN_CLASSNAMES.registrar}>{t('Registrar')}</span>
        <span className={COLUMN_CLASSNAMES.expires}>{t('Expires')}</span>
        <span className={COLUMN_CLASSNAMES.added}>{t('Added')}</span>
      </div>
      <ul className="divide-y divide-border">
        {domains.map((domain) => (
          <DomainRow key={domain.$id} orgId={orgId} domain={domain} now={now} />
        ))}
      </ul>
    </section>
  )
}

function DomainRow({
  orgId,
  domain,
  now,
}: {
  orgId: string
  domain: Models.Domain
  now: number
}) {
  const t = useT()
  const state = domainState(domain, now)
  const status =
    state === 'transfer'
      ? domain.transferStatus
        ? `${t('Transfer in progress')} · ${t(getDomainTransferStatusLabel(domain.transferStatus))}`
        : t('Transfer in progress')
      : state === 'unverified'
        ? t('Registrant verification pending')
        : state === 'overdue'
          ? t('Registrant verification overdue')
          : state === 'active'
            ? t('DNS managed by Appwrite')
            : state === 'external'
              ? t('External DNS')
              : t('Nameservers not pointed to Appwrite')
  const registeredWithAppwrite = domain.registrar?.toLowerCase() === 'appwrite'

  return (
    <li>
      <DomainContextMenu orgId={orgId} domain={domain}>
        <Link
          to="/organizations/$orgId/domains/$domainId"
          params={{ orgId, domainId: domain.$id }}
          className="flex items-center gap-4 px-5 py-3.5 transition-colors hover:bg-accent/30 focus-visible:bg-accent/30 focus-visible:outline-none"
        >
          <span className="flex h-9 w-9 shrink-0 items-center justify-center rounded-lg border border-border bg-muted/50">
            <HostnameFaviconIcon
              hostname={domain.domain}
              size="md"
              className="border-0 bg-transparent"
            />
          </span>
          <div className="min-w-0 flex-1">
            <p className="truncate text-[13px] font-medium text-foreground">
              <bdi dir="ltr">{domain.domain}</bdi>
            </p>
            <p className="mt-0.5 flex min-w-0 items-center gap-1.5 text-[12px] text-muted-foreground">
              <span
                aria-hidden
                className={cn(
                  'h-1.5 w-1.5 shrink-0 rounded-full',
                  STATE_DOT_CLASSNAMES[state],
                )}
              />
              <span className="truncate">{status}</span>
            </p>
          </div>
          <div className={COLUMN_CLASSNAMES.registrar}>
            {registeredWithAppwrite ? (
              <span className="flex items-center gap-1.5 text-[13px] text-foreground">
                <AppwriteMarkIcon className="size-3.5" />
                Appwrite
              </span>
            ) : (
              <span className="text-[13px] text-muted-foreground">
                {t('3rd party')}
              </span>
            )}
          </div>
          <div className={COLUMN_CLASSNAMES.expires}>
            <Expiry
              domain={domain}
              registeredWithAppwrite={registeredWithAppwrite}
              now={now}
            />
          </div>
          <div className={COLUMN_CLASSNAMES.added}>
            <DateTooltip
              date={domain.$createdAt}
              className="text-[13px] text-muted-foreground"
            />
          </div>
        </Link>
      </DomainContextMenu>
    </li>
  )
}

/**
 * Expiry and renewal of a registration Appwrite holds. A domain registered
 * elsewhere renews at its own registrar, so there is nothing to show.
 */
function Expiry({
  domain,
  registeredWithAppwrite,
  now,
}: {
  domain: Models.Domain
  registeredWithAppwrite: boolean
  now: number
}) {
  const t = useT()
  const expires = domain.expire ? Date.parse(domain.expire) : Number.NaN
  if (!registeredWithAppwrite || Number.isNaN(expires)) {
    return <span className="text-[13px] text-muted-foreground/60">-</span>
  }

  const days = Math.ceil((expires - now) / DAY)
  const expired = days <= 0
  const expiringSoon = !domain.autoRenewal && days <= EXPIRY_WARNING_DAYS
  const renewal = expired
    ? t('Expired')
    : expiringSoon
      ? days === 1
        ? t('Expires tomorrow')
        : t('Expires in {count} days').replace('{count}', String(days))
      : domain.autoRenewal
        ? t('Renews automatically')
        : t('Auto renewal off')

  return (
    <div className="min-w-0">
      <p
        className={cn(
          'truncate text-[13px] tabular-nums',
          expired ? 'text-red-600 dark:text-red-400' : 'text-foreground',
        )}
      >
        {formatLocalizedDate(new Date(expires), 'MMM d, yyyy')}
      </p>
      <p
        className={cn(
          'truncate text-[12px]',
          expired
            ? 'text-red-600 dark:text-red-400'
            : expiringSoon
              ? 'text-amber-600 dark:text-amber-400'
              : 'text-muted-foreground',
        )}
      >
        {renewal}
      </p>
    </div>
  )
}

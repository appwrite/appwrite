import { DnsReview } from '@/components/pages/organizations/$orgId/domains/_components/DnsReview'
import { Fragment, useState, useMemo, type ReactNode } from 'react'
import { useConsoleProfile } from '@/hooks/use-console-profile'
import { useConsoleVariables } from '@/lib/react-query/hooks/console-variables'
import {
  getLaggingRegions,
  isDnsUnverified,
  isWaitingForDns,
} from '@/lib/utils/status-badge'
import {
  getClaimRecord,
  getOwnershipCheck,
  getOwnershipHostname,
  getRecordName,
  getVerificationMethods,
  isCloud as isCloudEndpoint,
  isDomainClaimError,
  isOwnershipPending,
  type VerificationMethod,
} from '@/lib/utils/proxy-domains'
import { getErrorMessage } from '@/lib/utils/error-formatting'
import type { Models } from '@appwrite.io/console'
import {
  Loader2,
  ExternalLink,
  Info,
  AlertCircle,
  CheckCircle2,
  AlertTriangle,
  Check,
  Clock,
  X,
} from 'lucide-react'
import { Badge } from '@/components/ui/badge'
import { DateTooltip } from '@/components/global/shared/DateTooltip'
import { CopyableId } from '@/components/global/shared/CopyableId'
import { Tabs, TabsContent, TabsList, TabsTrigger } from '@/components/ui/tabs'
import {
  Table,
  TableBody,
  TableCell,
  TableHead,
  TableHeader,
  TableRow,
} from '@/components/ui/table'
import { Alert, AlertDescription, AlertTitle } from '@/components/ui/alert'
import {
  Popover,
  PopoverContent,
  PopoverTrigger,
} from '@/components/ui/popover'
import { DocsRouteLink } from '@/components/pages/docs/DocsRouteLink'
import { useT } from '@/lib/i18n/translate'
import { RuleStatusBadge } from './RuleStatusBadge'

export const DNS_PROVIDERS_LINK = '/docs/advanced/platform/custom-domains'

/**
 * An apex record that names a host, as a CNAME does. Providers call it ALIAS,
 * ANAME or CNAME flattening and answer it with the host's addresses.
 */
const ALIAS_TYPE = 'ALIAS or ANAME'

const TAB_LABELS: Record<VerificationMethod, string> = {
  cname: 'CNAME',
  alias: 'ALIAS',
  nameservers: 'Nameservers',
  a: 'A',
  aaaa: 'AAAA',
}

/** The tab of each record type that points the domain at Appwrite. */
const POINTING_METHODS: Record<string, VerificationMethod> = {
  CNAME: 'cname',
  A: 'a',
  AAAA: 'aaaa',
}

/**
 * The check of an ALIAS record. DNS answers an ALIAS with the target's
 * addresses, so the server's A and AAAA checks are its check: verified when
 * either is, otherwise the one that asks the most of the developer. It keeps
 * no current values or message: they are the addresses the domain resolves to,
 * never the target the developer set.
 */
function getAliasCheck(
  checks: Models.ProxyRuleRecord[] | null,
  value: string,
): Models.ProxyRuleRecord | undefined {
  const addresses =
    checks?.filter((check) => check.type === 'A' || check.type === 'AAAA') ?? []
  const check =
    addresses.find((c) => c.status === 'verified') ??
    addresses.find((c) => getLaggingRegions(c).length > 0) ??
    addresses.find((c) => c.status === 'mismatch') ??
    addresses.find((c) => c.status === 'failed') ??
    addresses[0]
  if (!check) return undefined
  return {
    ...check,
    type: ALIAS_TYPE,
    expected: value,
    current: [],
    message: '',
    regions: check.regions?.map((region) => ({ ...region, current: [] })),
  }
}

export type DomainVerificationError = {
  title: string
  message: string
  /** DNS not ready yet - show amber guidance instead of a hard error */
  pending?: boolean
}

/** Shared alert when proxy-rule DNS is not confirmed yet. */
export function dnsPendingVerificationError(
  t: (text: string) => string,
): DomainVerificationError {
  return {
    title: t('Domain not verified yet'),
    message: t(
      'DNS changes can take up to 48 hours to propagate. Confirm the records below at your DNS provider, wait a bit, then try again.',
    ),
    pending: true,
  }
}

/**
 * Toast for a verify call the DNS check did not pass. Appwrite checks a rule on
 * its own only for 3 days after it is added, so an older one is not checked
 * again until the next verify.
 */
export function notVerifiedYetMessage(
  t: (text: string) => string,
  rule: Models.ProxyRule,
): string {
  return isWaitingForDns(rule)
    ? t('Not verified yet. Appwrite keeps checking.')
    : t('Not verified yet. Verify again once the records are in place.')
}

/**
 * The next step of a rule another project tried to add: its ownership TXT
 * record, which the pointing records no longer replace. Past the automatic
 * check window nothing verifies the rule until the developer does.
 */
function getOwnershipBanner(
  t: (text: string) => string,
  rule: Models.ProxyRule,
  check: Models.ProxyRuleRecord,
): DnsBanner {
  const instruction = t(
    'Another project tried to add this domain. Add a TXT record {name} with the value {value}, then verify the domain again.',
  )
    .replace('{name}', getOwnershipHostname(check.name || rule.domain))
    .replace('{value}', check.expected)
  return {
    tone: 'error',
    prefix: t('{type} record').replace('{type}', check.type),
    text: isWaitingForDns(rule)
      ? instruction
      : `${instruction} ${t(
          'This domain was added more than 3 days ago, so Appwrite no longer checks it automatically.',
        )}`,
  }
}

/**
 * Alert for a failed verify call. A failed DNS check or a refused ownership
 * claim keeps the amber pending style; the claim step's own copy and record
 * table explain what to add, so the API's message is not repeated. Anything
 * else is a hard failure.
 */
export function domainVerificationError(
  t: (text: string) => string,
  error: unknown,
): DomainVerificationError {
  if (isDomainClaimError(error)) {
    return dnsPendingVerificationError(t)
  }
  return {
    title: t('Verification failed'),
    message: getErrorMessage(error, t('Failed to verify domain')),
  }
}

interface VerifyDomainContentProps {
  rule: Models.ProxyRule
  region?: string
  /** Compact layout for modals */
  compact?: boolean
  /** Omit card wrapper (e.g. when used inside a modal that provides its own container) */
  noCard?: boolean
  /**
   * Which resource the custom domain points to.
   * - 'api' → use `_APP_DOMAIN_TARGET_CNAME` from console variables (project endpoint host).
   * - 'function' / 'site' → when the active profile has `edgeNetwork` enabled,
   *   use the edge network CNAME (`appwrite.network`) instead of the project
   *   endpoint host. When edge network is off (self-hosted), functions use
   *   `_APP_DOMAIN_TARGET_CNAME` like API domains and sites use `_APP_DOMAIN_SITES`,
   *   matching the targets the server verifies against.
   * Defaults to 'api' for backward compatibility.
   */
  resourceType?: 'api' | 'function' | 'site'
  /** Inline verification error (string or structured alert) */
  verificationError?: DomainVerificationError | string | null
}

export type DnsRecord = {
  type: string
  name: string
  value: string
  ttl: number | null
  /** MX preference, shown when the table has a Priority column. */
  priority?: number
  badge?: string
  /** What DNS had for this record at the last check. */
  check?: Models.ProxyRuleRecord
  /** The record type that already verifies the domain, when this one is an unused alternative. */
  notNeeded?: string
  /** A record of another type that answers the name instead of this missing one, such as a provider's URL redirect. */
  conflict?: Models.ProxyRuleRecord
}

/** A section label, outlined so it never reads as a record status. */
const SECTION_BADGE =
  'border border-border bg-transparent text-[10px] shrink-0 font-medium text-muted-foreground'

const TABLE_HEAD =
  'px-4 py-3 text-[12px] font-semibold text-muted-foreground uppercase tracking-wider'

/**
 * Where a DNS provider put a record whose full domain was entered as the
 * host: it appends its zone, so `shop.example.com` lands at
 * `shop.example.com.example.com`. The server looks there for a 'misplaced'
 * check.
 */
function getMisplacedName(name: string): string {
  return `${name}.${getZone(name)}`
}

/** The zone a DNS provider appends to the host: the domain after its record name. */
export function getZone(name: string): string {
  const host = getRecordName(name)
  return host === '@' ? name : name.slice(host.length + 1)
}

/** The type of one record, on one line. The ALIAS type reads as a phrase. */
function RecordType({ type }: { type: string }) {
  const t = useT()
  return (
    <span className="whitespace-nowrap">
      {type === ALIAS_TYPE ? t('ALIAS or ANAME') : type}
    </span>
  )
}

/**
 * How a region's result reads in the region list. A region that is behind is
 * amber, not red: it only needs time. Red is for a lookup that failed.
 */
const REGION_STATUS: Record<
  string,
  { Icon: typeof Check; className: string; label: string }
> = {
  verified: {
    Icon: Check,
    className: 'text-emerald-600 dark:text-emerald-400',
    label: 'Sees your record',
  },
  missing: {
    Icon: Clock,
    className: 'text-amber-600 dark:text-amber-400',
    label: 'Not there yet',
  },
  mismatch: {
    Icon: Clock,
    className: 'text-amber-600 dark:text-amber-400',
    label: 'Not there yet',
  },
  failed: {
    Icon: X,
    className: 'text-red-600 dark:text-red-400',
    label: 'Lookup failed',
  },
}

/** Each region and what it sees, for a record that is still propagating. */
function RegionList({ regions }: { regions: Models.ProxyRuleRecordRegion[] }) {
  const t = useT()
  const muted = 'text-muted-foreground'
  const values = 'font-mono break-all text-foreground'
  return (
    <ul className="grid grid-cols-[auto_auto_minmax(0,1fr)] items-baseline gap-x-2.5 gap-y-1.5 text-start">
      {regions.map((region) => {
        // A status a newer server adds reads as not there yet
        const { Icon, className, label } =
          REGION_STATUS[region.status] ?? REGION_STATUS.missing
        let seen: ReactNode
        if (region.status === 'failed') {
          seen = <span className={muted}>{t('lookup failed')}</span>
        } else if (region.current.length === 0) {
          // An ALIAS keeps no values: they are addresses the developer never set.
          seen = (
            <span className={muted}>
              {region.status === 'verified'
                ? t('sees it')
                : t('not visible yet')}
            </span>
          )
        } else if (region.status === 'mismatch') {
          // Split around the value so each language places it in its order.
          const [before = '', after = ''] =
            t('still sees {value}').split('{value}')
          seen = (
            <>
              {before && <span className={muted}>{before}</span>}
              <span className={values} dir="ltr">
                {region.current.join(', ')}
              </span>
              {after && <span className={muted}>{after}</span>}
            </>
          )
        } else {
          seen = (
            <span className={values} dir="ltr">
              {region.current.join(', ')}
            </span>
          )
        }
        return (
          <li key={region.id} className="contents">
            <span className="text-foreground">{region.name}</span>
            <Icon
              className={`h-3.5 w-3.5 self-center ${className}`}
              role="img"
              aria-label={t(label)}
            />
            <span className="min-w-0">{seen}</span>
          </li>
        )
      })}
    </ul>
  )
}

/** The status pill of one record at the last check. */
function RecordStatus({
  record,
  waiting,
}: {
  record: DnsRecord
  /** Still inside the automatic check window. */
  waiting: boolean
}) {
  const t = useT()
  const { check, notNeeded } = record
  if (!check) return <span className="text-muted-foreground">-</span>
  const pill = 'text-[10px] shrink-0'
  if (check.status !== 'verified' && notNeeded) {
    return (
      <Badge
        variant="inactive"
        className={pill}
        title={t('Not needed. Your {type} record is set.').replace(
          '{type}',
          notNeeded,
        )}
      >
        {t('Not needed')}
      </Badge>
    )
  }
  // Some regions already see the record: it only needs time, so the pill
  // opens what each region sees instead of a status to act on.
  // Past the check window the record needs fixing, whatever some regions see
  if (
    waiting &&
    check.status !== 'verified' &&
    getLaggingRegions(check).length > 0
  ) {
    const regions = check.regions ?? []
    const seen = t('{n} of {total} regions see your record')
      .replace(
        '{n}',
        String(regions.filter((r) => r.status === 'verified').length),
      )
      .replace('{total}', String(regions.length))
    return (
      <Popover>
        <PopoverTrigger asChild>
          <button
            type="button"
            className="cursor-pointer rounded-md focus-visible:outline-none focus-visible:ring-[3px] focus-visible:ring-ring/50"
            aria-label={`${t('Propagating')}: ${seen}`}
          >
            <Badge variant="warning" className={pill}>
              {t('Propagating')}
              <Info aria-hidden />
            </Badge>
          </button>
        </PopoverTrigger>
        <PopoverContent align="end" className="w-auto max-w-xs p-3 text-xs">
          <p className="mb-2 font-medium text-foreground">{seen}</p>
          <RegionList regions={regions} />
        </PopoverContent>
      </Popover>
    )
  }
  const title = check.message || undefined
  switch (check.status) {
    case 'verified':
      return (
        <Badge variant="success" className={pill}>
          {t('Verified')}
        </Badge>
      )
    case 'missing':
      if (record.conflict) {
        return (
          <Badge
            variant="error"
            className={pill}
            title={record.conflict.message || undefined}
          >
            {t('Wrong type')}
          </Badge>
        )
      }
      return (
        <Badge variant="info" className={pill} title={title}>
          {waiting ? t('Not detected yet') : t('Not detected')}
        </Badge>
      )
    case 'mismatch':
      return (
        <Badge variant="error" className={pill} title={title}>
          {check.type === 'CAA' ? t('Blocks certificate') : t('Wrong value')}
        </Badge>
      )
    case 'misplaced':
      return (
        <Badge variant="error" className={pill} title={title}>
          {t('Wrong name')}
        </Badge>
      )
    default:
      return (
        <Badge variant="warning" className={pill} title={title}>
          {t("Couldn't check")}
        </Badge>
      )
  }
}

/**
 * What DNS returned for a record, on one line: the first value, then all of
 * them in a popover, as IPv6 addresses would wrap the line. A popover opens
 * on tap too, where a tooltip would not.
 */
function FoundValues({
  values,
  wrong,
  label,
}: {
  values: string[]
  /** Underline the value as the one to change. */
  wrong: boolean
  /** Lead-in before the values, `Found:` by default. */
  label?: string
}) {
  const t = useT()
  const [first, ...rest] = values
  return (
    <p className="flex min-w-0 items-baseline gap-1.5 text-[12px] text-muted-foreground">
      <span className="shrink-0">{label ?? t('Found:')}</span>
      <span
        className={`min-w-0 truncate pb-1 font-mono text-foreground ${wrong ? 'underline decoration-wavy decoration-red-500 underline-offset-2' : ''}`}
        title={first}
      >
        {first}
      </span>
      {rest.length > 0 && (
        <Popover>
          <PopoverTrigger asChild>
            <button
              type="button"
              className="shrink-0 cursor-pointer rounded-sm whitespace-nowrap underline decoration-dotted underline-offset-2 hover:text-foreground focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring"
            >
              {t('and {n} more').replace('{n}', String(rest.length))}
            </button>
          </PopoverTrigger>
          <PopoverContent align="start" className="w-auto max-w-sm p-3 text-xs">
            <ul className="space-y-0.5 font-mono">
              {values.map((value) => (
                <li key={value} className="break-all">
                  {value}
                </li>
              ))}
            </ul>
          </PopoverContent>
        </Popover>
      )}
    </p>
  )
}

/** One group of records: a heading, a badge, then the records with their status. */
function RecordSection({
  title,
  badge,
  records,
  waiting,
  children,
}: {
  title: string
  badge: string
  records: DnsRecord[]
  waiting: boolean
  children?: ReactNode
}) {
  const t = useT()
  // The ALIAS type takes three words, so its column is wider.
  const typeWidth = records.some((r) => r.type === ALIAS_TYPE)
    ? 'w-[160px]'
    : 'w-[88px]'
  return (
    <section className="space-y-3">
      <div className="flex items-center gap-2">
        <h4 className="text-[14px] font-semibold text-foreground">{title}</h4>
        <Badge variant="outline" className={SECTION_BADGE}>
          {badge}
        </Badge>
      </div>
      <div className="overflow-hidden rounded-lg border border-border">
        <Table className="table-fixed">
          <TableHeader>
            <TableRow className="hover:bg-transparent border-b border-border">
              <TableHead className={`${typeWidth} ${TABLE_HEAD}`}>
                {t('Type')}
              </TableHead>
              <TableHead className={`w-[22%] ${TABLE_HEAD}`}>
                {t('Name')}
              </TableHead>
              <TableHead className={TABLE_HEAD}>{t('Value')}</TableHead>
              <TableHead
                className={`hidden sm:table-cell w-[72px] ${TABLE_HEAD}`}
              >
                TTL
              </TableHead>
              <TableHead className={`w-[156px] ${TABLE_HEAD} text-end`}>
                {t('Status')}
              </TableHead>
            </TableRow>
          </TableHeader>
          <TableBody>
            {records.map((r) => {
              // A misplaced record is wrong where it is, not in its value.
              const misplaced =
                r.check?.status === 'misplaced' &&
                !r.notNeeded &&
                getLaggingRegions(r.check).length === 0
              // Another record type answers where this one is missing.
              const conflict =
                r.check?.status === 'missing' && !r.notNeeded
                  ? r.conflict
                  : undefined
              // A propagating record shows what each region sees in its pill.
              const propagating =
                !!r.check && getLaggingRegions(r.check).length > 0
              const found =
                r.check?.status === 'mismatch' && !r.notNeeded && !propagating
                  ? r.check.current
                  : misplaced && r.check
                    ? [getMisplacedName(r.check.name)]
                    : (conflict?.current ?? [])
              return (
                <Fragment key={`${r.type}-${r.value}`}>
                  <TableRow className={found.length ? 'border-b-0' : undefined}>
                    <TableCell className="px-4 py-3 font-mono text-[12px]">
                      <RecordType type={r.type} />
                    </TableCell>
                    <TableCell
                      className="px-4 py-3 font-mono text-[12px]"
                      title={r.name || undefined}
                    >
                      <CopyableId
                        id={r.name}
                        variant="inline"
                        size="md"
                        constrainToContainer
                        showCopyOnHover={false}
                        className="-my-1.5 -ms-2.5"
                      />
                    </TableCell>
                    <TableCell className="px-4 py-3" title={r.value}>
                      <CopyableId
                        id={r.value}
                        variant="inline"
                        size="md"
                        constrainToContainer
                        showCopyOnHover={false}
                        className="-my-1.5 -ms-2.5"
                      />
                    </TableCell>
                    <TableCell className="hidden sm:table-cell px-4 py-3 text-[12px] text-muted-foreground">
                      {r.ttl ?? '-'}
                    </TableCell>
                    <TableCell className="px-4 py-3 text-end">
                      <RecordStatus record={r} waiting={waiting} />
                    </TableCell>
                  </TableRow>
                  {found.length > 0 && (
                    <TableRow className="hover:bg-transparent">
                      <TableCell colSpan={2} className="px-4 pt-0 pb-3" />
                      <TableCell colSpan={3} className="px-4 pt-0 pb-3">
                        <FoundValues
                          values={found}
                          wrong={r.type !== 'CAA'}
                          label={
                            misplaced
                              ? t('Found at:')
                              : conflict
                                ? t('Found {type}:').replace(
                                    '{type}',
                                    conflict.type,
                                  )
                                : undefined
                          }
                        />
                      </TableCell>
                    </TableRow>
                  )}
                </Fragment>
              )
            })}
          </TableBody>
        </Table>
      </div>
      {children}
    </section>
  )
}

type DnsBannerTone = 'info' | 'error' | 'warning' | 'success'

const DNS_BANNER_TONES: Record<
  DnsBannerTone,
  { className: string; Icon: typeof Info }
> = {
  info: {
    className:
      'border-blue-500/30 bg-blue-500/5 [&>svg]:text-blue-600 dark:[&>svg]:text-blue-400',
    Icon: Info,
  },
  error: {
    className:
      'border-red-500/30 bg-red-500/10 [&>svg]:text-red-600 dark:[&>svg]:text-red-400',
    Icon: AlertTriangle,
  },
  warning: {
    className:
      'border-amber-500/30 bg-amber-500/10 [&>svg]:text-amber-600 dark:[&>svg]:text-amber-400',
    Icon: AlertCircle,
  },
  success: {
    className:
      'border-emerald-500/30 bg-emerald-500/5 [&>svg]:text-emerald-600 dark:[&>svg]:text-emerald-400',
    Icon: CheckCircle2,
  },
}

type DnsBanner = {
  tone: DnsBannerTone
  /** Bold lead-in, e.g. "CNAME record" */
  prefix?: string
  text: string
  /** The DNS checks passed; what is left is the certificate. */
  dnsSetUp?: boolean
}

/** One problem, or the next step, above the records. */
function DnsBannerAlert({ banner }: { banner: DnsBanner }) {
  const t = useT()
  const { className, Icon } = DNS_BANNER_TONES[banner.tone]
  return (
    <Alert variant="default" className={className}>
      <Icon className="h-4 w-4" />
      <AlertDescription className="flex w-full items-start justify-between gap-4 text-[13px]">
        <p className="min-w-0 break-words text-muted-foreground">
          {banner.prefix && (
            <span className="font-medium text-foreground">
              {banner.prefix}:{' '}
            </span>
          )}
          {banner.text}
        </p>
        {banner.tone !== 'success' && (
          <DocsRouteLink
            href={DNS_PROVIDERS_LINK}
            className="inline-flex shrink-0 items-center gap-1 font-medium text-foreground hover:underline"
          >
            <ExternalLink className="h-3.5 w-3.5" />
            {t('Docs')}
          </DocsRouteLink>
        )}
      </AlertDescription>
    </Alert>
  )
}

/**
 * What the stored checks ask of the developer: one banner per problem, or the
 * next step when nothing is wrong. CNAME, A and AAAA are alternatives, so a
 * wrong one stops mattering once another is verified.
 */
function getDnsBanners(
  t: (text: string) => string,
  rule: Models.ProxyRule,
  pointing: Models.ProxyRuleRecord[],
  caa: Models.ProxyRuleRecord | undefined,
  conflict: Models.ProxyRuleRecord | undefined,
): DnsBanner[] {
  const verified = pointing.find((check) => check.status === 'verified')
  const banners: DnsBanner[] = []
  // A CAA record some regions already accept is still propagating, not wrong
  if (caa?.status === 'mismatch' && getLaggingRegions(caa).length === 0) {
    banners.push({
      tone: 'error',
      prefix: t('CAA record'),
      text: t(
        'A CAA record on your domain blocks the certificate. Add the CAA record below next to it (recommended), or delete your existing CAA records.',
      ),
    })
  }
  if (!verified && conflict) {
    banners.push({
      tone: 'error',
      prefix: t('{type} record').replace('{type}', conflict.type),
      text: t(
        'Your domain has an {type} record ({found}) instead of a CNAME, often a URL redirect or parking record at your DNS provider. Delete it, then add the CNAME below.',
      )
        .replace('{type}', conflict.type)
        .replace('{found}', conflict.current[0] ?? ''),
    })
  }
  if (!verified) {
    for (const check of pointing) {
      // A record some regions already see only needs time.
      if (getLaggingRegions(check).length > 0) continue
      if (check.status === 'misplaced') {
        banners.push({
          tone: 'error',
          prefix: t('{type} record').replace('{type}', check.type),
          text: t(
            'It was added as {found}. In your DNS provider, enter only {name} as the host.',
          )
            .replace('{found}', getMisplacedName(check.name))
            .replace('{name}', getRecordName(check.name)),
        })
        continue
      }
      if (check.status !== 'mismatch') continue
      // DNS shows no ALIAS target, only the addresses it resolves to.
      if (check.type === ALIAS_TYPE) {
        banners.push({
          tone: 'error',
          prefix: t('{type} record').replace('{type}', t('ALIAS or ANAME')),
          text: t(
            'Your domain points somewhere else. Set this record to {value}.',
          ).replace('{value}', check.expected),
        })
        continue
      }
      const more =
        check.current.length > 1
          ? ` ${t('and {n} more').replace('{n}', String(check.current.length - 1))}`
          : ''
      banners.push({
        tone: 'error',
        prefix: t('{type} record').replace('{type}', check.type),
        text: t('It points to {found}. Change it to {value}.')
          .replace('{found}', `${check.current[0] ?? ''}${more}`)
          .replace('{value}', check.expected),
      })
    }
  }
  if (banners.length > 0) return banners

  // Some regions see the record and others do not yet: nothing to fix, and
  // not a failure on Appwrite's side either.
  // Only while Appwrite still checks on its own: past that window it needs fixing.
  const propagating =
    verified || !isWaitingForDns(rule)
      ? undefined
      : pointing.find((check) => getLaggingRegions(check).length > 0)
  if (propagating) {
    const regions = propagating.regions ?? []
    const seen = regions.filter((r) => r.status === 'verified').length
    return [
      {
        tone: 'warning',
        prefix: t('DNS is still propagating'),
        text: `${t('{n} of {total} regions see your new record.')
          .replace('{n}', String(seen))
          .replace('{total}', String(regions.length))} ${t(
          "This usually finishes within an hour, and Appwrite keeps checking. You don't need to change anything.",
        )}`,
      },
    ]
  }
  if (!verified && pointing.some((check) => check.status === 'failed')) {
    return [
      {
        tone: 'warning',
        prefix: t('DNS lookup'),
        text: t(
          "We couldn't check DNS. This is on our side; Appwrite will try again.",
        ),
      },
    ]
  }
  if (!verified) {
    return [
      isDnsUnverified(rule) && !isWaitingForDns(rule)
        ? {
            tone: 'error',
            prefix: t('Domain verification'),
            text: t(
              'Automatic checks have stopped. Fix the records below, then verify again.',
            ),
          }
        : {
            tone: 'info',
            text: t(
              'Add the records below at your DNS provider. Appwrite checks again automatically for 3 days.',
            ),
          },
    ]
  }
  // A failed lookup says nothing about the CAA record, so it asks for no change.
  if (caa?.status === 'failed') {
    return [
      {
        tone: 'warning',
        prefix: t('CAA record'),
        text: t(
          "We couldn't check the CAA record. This is on our side; Appwrite will try again.",
        ),
      },
    ]
  }
  if (caa?.required && caa.status !== 'verified') {
    return [
      {
        tone: 'info',
        prefix: t('CAA record'),
        text: t(
          'Your {type} record is set. Add the CAA record below to finish.',
        ).replace('{type}', verified.type),
      },
    ]
  }
  // The certificate can still be stuck, as the status badge shows.
  if (
    rule.status === 'verifying' &&
    rule.certificateStatus === 'blocked' &&
    !!rule.logs?.length
  ) {
    return [
      {
        tone: 'warning',
        prefix: t('DNS is set up'),
        text: t(
          'The certificate is waiting on a DNS record. Add the record shown in View logs.',
        ),
        dnsSetUp: true,
      },
    ]
  }
  // Nothing retries an unverified rule, so the next step is Retry.
  if (rule.status === 'unverified' && rule.certificateStatus) {
    return [
      {
        tone: 'warning',
        prefix: t('DNS is set up'),
        text:
          rule.certificateStatus === 'blocked'
            ? t(
                'The certificate is waiting on a DNS record. Add the record shown in View logs, then Retry.',
              )
            : t(
                'The SSL certificate could not be issued. Check View logs, then Retry.',
              ),
        dnsSetUp: true,
      },
    ]
  }
  return [
    {
      tone: 'success',
      prefix: t('DNS is set up'),
      text:
        rule.status === 'verified'
          ? t('All records are verified.')
          : rule.status === 'verifying'
            ? t(
                'SSL certificate is being issued. This usually takes a couple of minutes.',
              )
            : t('Appwrite will issue the SSL certificate next.'),
      dnsSetUp: true,
    },
  ]
}

/** Added · Status · Last check, above the records. */
function DnsCheckMeta({
  rule,
  checkedAt,
  regionCount,
}: {
  rule: Models.ProxyRule
  checkedAt: string
  /** How many regions checked DNS, 0 when the server does not say. */
  regionCount: number
}) {
  const t = useT()
  const label = 'text-[12px] text-muted-foreground'
  const value = 'mt-0.5 flex h-6 items-center text-[13px] text-foreground'
  return (
    <dl className="grid grid-cols-3 gap-4">
      <div className="min-w-0">
        <dt className={label}>{t('Added')}</dt>
        <dd className={value}>
          <DateTooltip date={rule.$createdAt} live />
        </dd>
      </div>
      <div className="min-w-0">
        <dt className={label}>{t('Status')}</dt>
        <dd className={value}>
          <RuleStatusBadge rule={rule} />
        </dd>
      </div>
      <div className="min-w-0">
        <dt className={label}>{t('Last check')}</dt>
        <dd className={value}>
          <DateTooltip date={checkedAt} live />
        </dd>
        {regionCount > 1 && (
          <dd className="mt-0.5 text-[12px] text-muted-foreground">
            {t('Checked from {n} regions').replace('{n}', String(regionCount))}
          </dd>
        )}
      </div>
    </dl>
  )
}

export function DnsRecordsTable({
  records,
  showTtl,
  showPriority = false,
  compact = false,
  fullValues = false,
}: {
  records: DnsRecord[]
  showTtl: boolean
  showPriority?: boolean
  /** Hide the TTL column, e.g. in modals */
  compact?: boolean
  /** Show name and value in full, wrapping long ones, instead of cutting them with an ellipsis. */
  fullValues?: boolean
}) {
  const t = useT()
  const ttl = showTtl && !compact
  return (
    <Table>
      <TableHeader>
        <TableRow className="hover:bg-transparent border-b border-border">
          <TableHead className="px-4 py-3 text-[12px] font-semibold text-muted-foreground uppercase tracking-wider">
            {t('Type')}
          </TableHead>
          <TableHead className="px-4 py-3 text-[12px] font-semibold text-muted-foreground uppercase tracking-wider">
            {t('Name')}
          </TableHead>
          <TableHead className="px-4 py-3 text-[12px] font-semibold text-muted-foreground uppercase tracking-wider">
            {t('Value')}
          </TableHead>
          {showPriority && (
            <TableHead className="px-4 py-3 text-[12px] font-semibold text-muted-foreground uppercase tracking-wider text-end">
              {t('Priority')}
            </TableHead>
          )}
          {ttl && (
            <TableHead className="hidden sm:table-cell px-4 py-3 text-[12px] font-semibold text-muted-foreground uppercase tracking-wider text-end">
              TTL
            </TableHead>
          )}
        </TableRow>
      </TableHeader>
      <TableBody>
        {records.map((r, i) => (
          <Fragment key={`${r.type}-${i}`}>
            <TableRow>
              <TableCell className="px-4 py-3 font-mono text-[12px]">
                <span className="inline-flex flex-wrap items-center gap-1.5">
                  <RecordType type={r.type} />
                  {r.badge ? (
                    <Badge
                      variant={
                        r.check?.required || r.badge === 'Required'
                          ? 'warning'
                          : 'success'
                      }
                      className="text-[10px] shrink-0 font-sans font-medium normal-case tracking-normal"
                    >
                      {t(r.badge)}
                    </Badge>
                  ) : null}
                </span>
              </TableCell>
              <TableCell
                className="px-4 py-3 font-mono text-[12px]"
                title={r.name || undefined}
              >
                {r.name ? (
                  <CopyableId
                    id={r.name}
                    variant="inline"
                    size="md"
                    maxWidth={180}
                    wrap={fullValues}
                    dir="ltr"
                    showCopyOnHover={false}
                    className="-my-1.5 -ms-2.5"
                  />
                ) : (
                  '-'
                )}
              </TableCell>
              <TableCell className="px-4 py-3" title={r.value}>
                <CopyableId
                  id={r.value}
                  variant="inline"
                  size="md"
                  maxWidth={200}
                  wrap={fullValues}
                  dir="ltr"
                  showCopyOnHover={false}
                  className="-my-1.5 -ms-2.5"
                />
              </TableCell>
              {showPriority && (
                <TableCell className="px-4 py-3 text-end text-[12px] text-muted-foreground">
                  {r.priority ?? '-'}
                </TableCell>
              )}
              {ttl && (
                <TableCell className="hidden sm:table-cell px-4 py-3 text-end text-[12px] text-muted-foreground">
                  {r.ttl ?? '-'}
                </TableCell>
              )}
            </TableRow>
          </Fragment>
        ))}
      </TableBody>
    </Table>
  )
}

/** Amber "not verified yet" or red failure alert above the DNS records. */
export function DomainVerificationAlert({
  error,
}: {
  error?: DomainVerificationError | string | null
}) {
  const t = useT()
  const structuredError = error && typeof error !== 'string' ? error : null
  const plainError = typeof error === 'string' ? error : null
  const errorPending = structuredError?.pending ?? false
  const errorTitle =
    structuredError?.title ?? (plainError ? t('Verification failed') : null)
  const errorMessage = structuredError?.message ?? plainError

  if (!errorMessage || !errorTitle) return null

  return (
    <Alert
      variant="default"
      className={
        errorPending
          ? 'border-amber-500/30 bg-amber-500/10 [&>svg]:text-amber-600 dark:[&>svg]:text-amber-400'
          : 'border-red-500/30 bg-red-500/10 [&>svg]:text-red-600 dark:[&>svg]:text-red-400'
      }
    >
      {errorPending ? (
        <Info className="h-4 w-4" />
      ) : (
        <AlertCircle className="h-4 w-4" />
      )}
      <AlertTitle
        className={
          errorPending
            ? 'text-[13px] font-medium text-amber-700 dark:text-amber-400'
            : 'text-[13px] font-medium text-red-600 dark:text-red-400'
        }
      >
        {errorTitle}
      </AlertTitle>
      <AlertDescription
        className={
          errorPending
            ? 'text-[13px] text-amber-700/90 dark:text-amber-400/90'
            : 'text-[13px] text-red-600 dark:text-red-400'
        }
      >
        {errorMessage}
      </AlertDescription>
    </Alert>
  )
}

export function VerifyDomainContent({
  rule,
  region,
  compact,
  noCard,
  resourceType = 'api',
  verificationError,
}: VerifyDomainContentProps) {
  const t = useT()
  const [activeTab, setActiveTab] = useState<string | null>(null)
  const {
    cname: rawCname,
    a,
    aaaa,
    caa,
    nameservers,
    sitesDomain,
    isLoading,
    error,
  } = useConsoleVariables(region)
  // The records the last DNS check saved. Older servers and rules nobody
  // checked have none, and the screen shows only the records to add.
  const records: Models.ProxyRuleRecord[] | null | undefined = rule.records
  const checks = records?.length ? records : null
  // A subdomain points with its CNAME, so an A or AAAA record found where the
  // CNAME is missing answers in its place: a provider's URL redirect or parking
  // record, which never reaches Appwrite.
  const conflict =
    getRecordName(rule.domain) !== '@' &&
    checks?.some(
      (check) =>
        check.type === 'CNAME' &&
        check.status === 'missing' &&
        getLaggingRegions(check).length === 0,
    )
      ? checks.find(
          (check) =>
            (check.type === 'A' || check.type === 'AAAA') &&
            check.status === 'mismatch' &&
            check.current.length > 0 &&
            getLaggingRegions(check).length === 0,
        )
      : undefined

  const isCloud = useMemo(() => isCloudEndpoint(), [])

  const { features } = useConsoleProfile()
  const edgeNetworkEnabled = features.edgeNetwork

  // For Function and Site custom domains, when the active profile has the edge
  // network enabled the CNAME must target the edge network host
  // (`appwrite.network`) - not the project endpoint host returned by
  // `_APP_DOMAIN_TARGET_CNAME` (which only applies to custom API domains).
  // For region-pinned routing users can use `<region>.appwrite.run`.
  // Self-hosted verifies function domains against `_APP_DOMAIN_TARGET_CNAME`
  // (same as API domains) and site domains against `_APP_DOMAIN_SITES`.
  const cname = useMemo(() => {
    if (resourceType === 'function' || resourceType === 'site') {
      if (edgeNetworkEnabled) {
        return 'appwrite.network'
      }
      if (resourceType === 'site') {
        return sitesDomain || rawCname
      }
    }
    return rawCname
  }, [edgeNetworkEnabled, resourceType, rawCname, sitesDomain])

  // Older servers send `0 issue ""` for an unset CAA target, a record that
  // would block every CA.
  const hasCaa = !!caa && caa !== '0 issue ""'

  const tabOptions = getVerificationMethods({
    domain: rule.domain,
    cloud: isCloud,
    cname,
    a,
    aaaa,
    nameservers,
  }).map((id) => ({ id, label: TAB_LABELS[id] }))

  const normalize = (value: string) => {
    const trimmed = value.trim().toLowerCase()
    return trimmed.endsWith('.') ? trimmed.slice(0, -1) : trimmed
  }

  // The server's check for the record of this type and value. There is at
  // most one CAA check, so it matches on type alone.
  const findCheck = (type: string, value: string) =>
    checks?.find(
      (check) =>
        check.type === type &&
        (type === 'CAA' || normalize(check.expected) === normalize(value)),
    )

  // A function domain accepts more than one CNAME target. When DNS points at
  // another accepted one, that target is the one shown, with its check.
  const verifiedCname = checks?.find(
    (check) => check.type === 'CNAME' && check.status === 'verified',
  )?.expected

  // Once one record points the domain at Appwrite, the others are not needed.
  // A record some regions already see counts too: it is only propagating.
  const verifiedType =
    checks?.find(
      (check) => check.type in POINTING_METHODS && check.status === 'verified',
    )?.type ??
    checks?.find(
      (check) =>
        check.type in POINTING_METHODS && getLaggingRegions(check).length > 0,
    )?.type

  const getRecord = (type: string, value: string): DnsRecord => {
    const check = findCheck(type, value)
    return {
      type,
      name: getRecordName(rule.domain),
      value,
      ttl: 3600,
      check,
      // The propagating record is the one that points the domain, so it is
      // never an unused alternative of itself.
      notNeeded:
        check &&
        check.status !== 'verified' &&
        !(check.type === verifiedType && getLaggingRegions(check).length > 0)
          ? verifiedType
          : undefined,
    }
  }

  // The record each method asks for, with the status of its last check.
  const getPointingRecord = (method: VerificationMethod): DnsRecord | null => {
    switch (method) {
      case 'cname': {
        if (!cname) return null
        const record = getRecord('CNAME', verifiedCname ?? cname)
        return record.check?.status === 'missing' && conflict
          ? { ...record, conflict }
          : record
      }
      case 'alias':
        return cname
          ? {
              type: ALIAS_TYPE,
              name: '@',
              value: cname,
              ttl: 3600,
              check: getAliasCheck(checks, cname),
            }
          : null
      case 'a':
        return a ? getRecord('A', a) : null
      case 'aaaa':
        return aaaa ? getRecord('AAAA', aaaa) : null
      default:
        return null
    }
  }

  // The pointing records are alternatives: any one found verifies the domain.
  const isMethodVerified = (method: VerificationMethod) =>
    getPointingRecord(method)?.check?.status === 'verified'

  // The tab whose record verifies the domain opens first.
  const verifiedMethod = tabOptions.find((tab) => isMethodVerified(tab.id))?.id

  const selectedTab =
    activeTab && tabOptions.some((tab) => tab.id === activeTab)
      ? (activeTab as VerificationMethod)
      : (verifiedMethod ?? tabOptions[0]?.id ?? 'cname')

  if (isLoading) {
    return (
      <div className="flex min-h-[180px] items-center justify-center">
        <Loader2 className="h-5 w-5 animate-spin text-muted-foreground" />
      </div>
    )
  }

  if (error || tabOptions.length === 0) {
    return (
      <Alert variant="default" className="border-red-500/30 bg-red-500/10">
        <AlertCircle className="h-4 w-4 text-red-600 dark:text-red-400" />
        <AlertDescription className="text-[13px] text-red-600 dark:text-red-400">
          {t('Failed to load DNS instructions. Please try again.')}
        </AlertDescription>
      </Alert>
    )
  }

  const recordNote = t(
    'Add the following record(s) to your DNS provider. Note that DNS changes may take up to 48 hours to propagate fully.',
  )
  const nameserverNote = t(
    'Add the following nameservers on your DNS provider. Note that DNS changes may take up to 48 hours to propagate fully.',
  )

  const aliasNote = (
    <p className="text-[13px] text-muted-foreground">
      {t(
        'Called CNAME flattening on Cloudflare (set it to DNS only) and Alias on Route 53. Some providers name it ANAME.',
      )}
    </p>
  )

  // Providers append the zone to the host, so a full domain there lands one
  // zone too deep. An apex is entered as @, which needs no note.
  const recordName = getRecordName(rule.domain)
  const hostNote = recordName !== '@' && (
    <p className="text-[13px] text-muted-foreground">
      {t(
        "Enter only {name} in your DNS provider's Host or Name field. Most providers add {apex} for you.",
      )
        .replace('{name}', recordName)
        .replace('{apex}', getZone(rule.domain))}
    </p>
  )

  // The CAA row: recommended from the console variables, required once the
  // server checks it.
  const caaCheck = findCheck('CAA', '')
  const caaRecord: DnsRecord | null =
    hasCaa || caaCheck
      ? {
          type: 'CAA',
          // A blocking CAA record can sit on a parent of the domain, and the
          // new one goes next to it.
          name:
            caaCheck?.status === 'mismatch'
              ? getRecordName(caaCheck.name)
              : '@',
          value: hasCaa
            ? caa!
            : caaCheck!.expected.includes(' ')
              ? caaCheck!.expected
              : `0 issue "${caaCheck!.expected}"`,
          ttl: 3600,
          badge: caaCheck?.required ? 'Required' : 'Recommended',
          check: caaCheck,
        }
      : null

  const getNote = (method: VerificationMethod) =>
    method === 'nameservers' ? nameserverNote : recordNote

  const getNameserverRecords = (): DnsRecord[] =>
    nameservers.map((ns) => ({ type: 'NS', name: '@', value: ns, ttl: null }))

  // Without stored checks, each tab lists its record and the CAA record.
  const methodContent = (method: VerificationMethod) => {
    if (method === 'nameservers') {
      return (
        <DnsRecordsTable records={getNameserverRecords()} showTtl={false} />
      )
    }
    const record = getPointingRecord(method)
    const rows = [
      ...(record ? [record] : []),
      ...(caaRecord ? [caaRecord] : []),
    ]
    return (
      <div className="space-y-3">
        <DnsRecordsTable records={rows} showTtl={true} compact={compact} />
        {method === 'alias' && aliasNote}
      </div>
    )
  }

  // With stored checks, the records are grouped by what they do, each with
  // the status of its last check. The pointing records are alternatives.
  const pointingRecords = tabOptions.flatMap((tab) => {
    const record = getPointingRecord(tab.id)
    return record ? [record] : []
  })
  // A record that verifies the domain counts even when this screen does not
  // ask for it, e.g. an A record on a subdomain.
  const pointingChecks = [
    ...pointingRecords.flatMap((record) =>
      record.check ? [record.check] : [],
    ),
    ...(checks ?? []).filter(
      (check) => check.type in POINTING_METHODS && check.status === 'verified',
    ),
  ]
  const offersNameservers = tabOptions.some((tab) => tab.id === 'nameservers')
  const ownershipCheck = getOwnershipCheck(rule)
  const ownershipRecord: DnsRecord | null = ownershipCheck
    ? {
        ...getClaimRecord(
          ownershipCheck.name || rule.domain,
          ownershipCheck.expected,
        ),
        check: ownershipCheck,
      }
    : null
  const dnsBanners = checks
    ? getDnsBanners(t, rule, pointingChecks, caaCheck, conflict)
    : []
  // While ownership is unproven, DNS being set up does not lead to a certificate.
  const banners =
    ownershipCheck && isOwnershipPending(rule)
      ? [
          getOwnershipBanner(t, rule, ownershipCheck),
          ...dnsBanners.filter((banner) => !banner.dnsSetUp),
        ]
      : dnsBanners
  // The banners above the records already say what to do next, so they
  // replace the generic "wait and try again" alert. The rule updates live, so
  // that alert also goes once its DNS has passed.
  const dnsSetUp = banners.some((banner) => banner.dnsSetUp)
  const shownError =
    (banners.length > 0 || !isDnsUnverified(rule)) &&
    typeof verificationError === 'object' &&
    verificationError?.pending
      ? null
      : verificationError

  // Each record's update time is its last check, so the newest is the domain's
  const checkedAt =
    checks?.reduce(
      (last, check) => (check.$updatedAt > last ? check.$updatedAt : last),
      '',
    ) || rule.$updatedAt

  const checkedRecords = checks ? (
    <div className="space-y-6">
      <DnsCheckMeta
        rule={rule}
        checkedAt={checkedAt}
        regionCount={Math.max(
          0,
          ...checks.map((check) => check.regions?.length ?? 0),
        )}
      />
      {/* Only the banners are live: the times above tick. */}
      <div role="status" aria-live="polite" className="space-y-3">
        {banners.map((banner) => (
          <DnsBannerAlert
            key={`${banner.tone}-${banner.prefix ?? ''}-${banner.text}`}
            banner={banner}
          />
        ))}
      </div>
      {pointingRecords.length > 0 && (
        <RecordSection
          title={t('Point your domain')}
          badge={
            pointingRecords.length > 1 ? t('Required · any one') : t('Required')
          }
          records={pointingRecords}
          waiting={isWaitingForDns(rule)}
        >
          {tabOptions.some((tab) => tab.id === 'alias') && aliasNote}
          {hostNote}
        </RecordSection>
      )}
      {ownershipRecord && (
        <RecordSection
          title={t('Prove you own the domain')}
          badge={ownershipCheck?.required ? t('Required') : t('Recommended')}
          records={[ownershipRecord]}
          waiting={isWaitingForDns(rule)}
        />
      )}
      {caaRecord && (
        <RecordSection
          title={t('Allow the SSL certificate')}
          badge={caaCheck?.required ? t('Required') : t('Recommended')}
          records={[caaRecord]}
          waiting={isWaitingForDns(rule)}
        />
      )}
      {offersNameservers && (
        <section className="space-y-3">
          <div className="flex items-center gap-2">
            <h4 className="text-[14px] font-semibold text-foreground">
              {t('Nameservers')}
            </h4>
            <Badge variant="outline" className={SECTION_BADGE}>
              {t('Alternative')}
            </Badge>
          </div>
          <p className="text-[13px] text-muted-foreground">{nameserverNote}</p>
          <DnsRecordsTable records={getNameserverRecords()} showTtl={false} />
        </section>
      )}
    </div>
  ) : null

  const cardClassName =
    'rounded-xl border border-border bg-card/50 overflow-hidden'
  const padX = compact ? 'px-4' : 'px-6'
  const padY = compact ? 'py-3' : 'py-4'

  const innerContent = (
    <>
      {!noCard && (
        <>
          <div className={`${padX} ${padY}`}>
            <h3 className="text-[15px] font-semibold text-foreground">
              {t('Verification')}
            </h3>
            <p className="text-[13px] text-muted-foreground font-mono mt-2">
              {rule.domain}
            </p>
          </div>
          <div className="border-t border-border" />
        </>
      )}
      <div className={noCard ? 'space-y-4' : `${padX} ${padY}`}>
        {checkedRecords ??
          (tabOptions.length === 1 ? (
            <>
              <p className="pb-3 text-[13px] text-muted-foreground">
                {getNote(tabOptions[0].id)}
              </p>
              {methodContent(tabOptions[0].id)}
            </>
          ) : (
            <Tabs
              value={selectedTab}
              onValueChange={setActiveTab}
              className="w-full"
            >
              <div className="pb-4">
                <TabsList>
                  {tabOptions.map((tab) => (
                    <TabsTrigger key={tab.id} value={tab.id}>
                      {tab.label}
                    </TabsTrigger>
                  ))}
                </TabsList>
              </div>
              {tabOptions.map((tab) => (
                <TabsContent key={tab.id} value={tab.id} className="mt-0">
                  <div className="pb-4">
                    <p className="pb-3 text-[13px] text-muted-foreground">
                      {getNote(tab.id)}
                    </p>
                    {methodContent(tab.id)}
                  </div>
                </TabsContent>
              ))}
            </Tabs>
          ))}
      </div>
      {!checks && (
        <>
          {!noCard && <div className="border-t border-border" />}
          <div className={noCard ? '' : `${padX} ${padY}`}>
            <p className="text-[13px] text-muted-foreground">
              {t(
                'A list of domain providers and their DNS settings is available',
              )}{' '}
              <DocsRouteLink
                className="inline-flex items-center gap-0.5 font-medium text-foreground underline hover:no-underline"
                href={DNS_PROVIDERS_LINK}
              >
                {t('here')}
                <ExternalLink className="h-3 w-3 shrink-0" />
              </DocsRouteLink>
              .
            </p>
          </div>
        </>
      )}
    </>
  )

  return (
    <div className={compact ? 'space-y-4' : 'space-y-6'}>
      {isCloud && ['api', 'deployment'].includes(rule.type) && (
        <DnsReview key={rule.$id} domain={rule.domain} ruleId={rule.$id} />
      )}
      <DomainVerificationAlert error={shownError} />
      {rule.status === 'verifying' && !dnsSetUp && (
        <Alert variant="default" className="border-blue-500/30 bg-blue-500/5">
          <AlertDescription className="text-[13px] text-muted-foreground">
            {t(
              "SSL certificate is being issued. This usually takes a few minutes. If the logs ask for a DNS record, add it where your domain's DNS is managed.",
            )}
          </AlertDescription>
        </Alert>
      )}
      {noCard ? (
        <div className="space-y-4">{innerContent}</div>
      ) : (
        <div className={cardClassName}>{innerContent}</div>
      )}
    </div>
  )
}

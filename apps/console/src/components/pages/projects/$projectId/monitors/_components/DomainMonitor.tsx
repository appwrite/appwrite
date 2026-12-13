import type { Models } from '@appwrite.io/console'
import { useQuery } from '@tanstack/react-query'
import { Link, useNavigate } from '@tanstack/react-router'
import { Gauge } from 'lucide-react'
import { Button } from '@/components/ui/button'
import {
  ContextMenuItem,
  ContextMenuSub,
  ContextMenuSubContent,
  ContextMenuSubTrigger,
} from '@/components/ui/context-menu'
import { DropdownMenuItem } from '@/components/ui/dropdown-menu'
import {
  Tooltip,
  TooltipContent,
  TooltipTrigger,
} from '@/components/ui/tooltip'
import {
  ContextMenuIcon,
  MenuItemContent,
} from '@/components/global/shared/ContextMenuIcon'
import type { ParsedMonitor } from '@/lib/appwrite/monitors'
import { domainUrl } from '@/lib/domains/url'
import {
  functionDomainsQueryOptions,
  siteDomainsQueryOptions,
} from '@/lib/react-query/hooks'
import { isSmtpRule } from '@/lib/function-smtp-domain'
import { useT } from '@/lib/i18n/translate'
import { openDialogAfterOverlayCloses } from '@/lib/utils/overlay-lock'
import { StatusPill, ruleState } from '../StatusPill'
import { useMonitorShortcuts } from './MonitorShortcuts'

/**
 * Uptime monitors on a function's or site's domains: the HTTP monitor that
 * already requests a domain, and a shortcut that opens Create monitor on it.
 */

/** Whether a Domains table shows its Monitor column: where monitors are on. */
export function useDomainMonitorsShown(): boolean {
  return useMonitorShortcuts() !== null
}

type DomainMonitor = {
  /** The HTTP monitor that already requests the domain. */
  monitor?: ParsedMonitor
  /** Opens Create monitor on the domain; absent where the viewer cannot create one. */
  create?: () => void
  /** Every check of a domain whose DNS is not verified fails, so it waits until it is. */
  verified: boolean
}

/** Null where monitors are off, and for email domains, which answer no HTTP request. */
function useDomainMonitor(rule: Models.ProxyRule): DomainMonitor | null {
  const t = useT()
  const shortcuts = useMonitorShortcuts()
  if (!shortcuts || isSmtpRule(rule)) return null
  const { monitors, onCreateProbe } = shortcuts
  return {
    monitor: findDomainMonitor(monitors, rule.domain),
    create: onCreateProbe
      ? () =>
          onCreateProbe('http', {
            name: `${t('Uptime')} · ${rule.domain}`,
            url: domainUrl(rule.domain),
          })
      : undefined,
    verified: rule.status === 'verified',
  }
}

/** The HTTP monitor that requests any URL on the domain, a firing one first. */
function findDomainMonitor(
  monitors: readonly ParsedMonitor[],
  domain: string,
): ParsedMonitor | undefined {
  const host = domain.toLowerCase()
  const watching = monitors.filter(
    (monitor) => monitor.type === 'http' && urlHost(monitor.url) === host,
  )
  return (
    watching.find((monitor) => ruleState(monitor) === 'firing') ?? watching[0]
  )
}

function urlHost(url: string | null | undefined): string | null {
  if (!url) return null
  try {
    return new URL(url).host.toLowerCase()
  } catch {
    return null
  }
}

/** A Domains table's Monitor cell: the domain's monitor state, or a shortcut to one. */
export function DomainMonitorCell({
  projectId,
  rule,
}: {
  projectId: string
  rule: Models.ProxyRule
}) {
  const t = useT()
  const domain = useDomainMonitor(rule)
  if (!domain) return null
  const { monitor, create, verified } = domain

  if (monitor) {
    return (
      <Link
        to="/projects/$projectId/monitors/$monitorId"
        params={{ projectId, monitorId: monitor.$id }}
        title={monitor.name}
        className="inline-flex"
      >
        <StatusPill status={ruleState(monitor)} />
      </Link>
    )
  }
  if (!create) {
    return <span className="text-[13px] text-muted-foreground">—</span>
  }
  const button = (
    <Button
      variant="outline"
      size="sm"
      className="h-7 gap-1.5 px-2.5 text-[12px]"
      disabled={!verified}
      onClick={create}
    >
      <Gauge className="size-3.5" />
      {t('Monitor uptime')}
    </Button>
  )
  if (verified) return button
  return (
    <Tooltip>
      <TooltipTrigger asChild>
        {/* A disabled button takes no pointer events: the wrapper holds the tooltip and keeps the click from opening the row. */}
        <span
          className="inline-flex"
          onClick={(event) => event.stopPropagation()}
        >
          {button}
        </span>
      </TooltipTrigger>
      <TooltipContent side="top">
        {t('Verify the domain to monitor its uptime.')}
      </TooltipContent>
    </Tooltip>
  )
}

/** A domain row's action menu item: its monitor, or Monitor uptime. */
export function DomainMonitorMenuItem({
  projectId,
  rule,
}: {
  projectId: string
  rule: Models.ProxyRule
}) {
  const t = useT()
  const domain = useDomainMonitor(rule)
  if (!domain) return null
  const { monitor, create, verified } = domain

  if (monitor) {
    return (
      <DropdownMenuItem asChild>
        <Link
          to="/projects/$projectId/monitors/$monitorId"
          params={{ projectId, monitorId: monitor.$id }}
        >
          <MenuItemContent icon={Gauge}>{t('View monitor')}</MenuItemContent>
        </Link>
      </DropdownMenuItem>
    )
  }
  if (!create) return null
  return (
    <DropdownMenuItem
      disabled={!verified}
      onClick={() => openDialogAfterOverlayCloses(create)}
    >
      <MenuItemContent icon={Gauge}>
        <MonitorUptimeLabel verified={verified} />
      </MenuItemContent>
    </DropdownMenuItem>
  )
}

/** A domain row's context menu item: its monitor, or Monitor uptime. */
export function DomainMonitorContextMenuItem({
  projectId,
  rule,
}: {
  projectId: string
  rule: Models.ProxyRule
}) {
  const t = useT()
  const navigate = useNavigate()
  const domain = useDomainMonitor(rule)
  if (!domain) return null
  const { monitor, create, verified } = domain

  if (monitor) {
    return (
      <ContextMenuItem
        onSelect={() =>
          void navigate({
            to: '/projects/$projectId/monitors/$monitorId',
            params: { projectId, monitorId: monitor.$id },
          })
        }
      >
        <ContextMenuIcon icon={Gauge} />
        {t('View monitor')}
      </ContextMenuItem>
    )
  }
  if (!create) return null
  return (
    <ContextMenuItem
      disabled={!verified}
      onSelect={() => openDialogAfterOverlayCloses(create)}
    >
      <ContextMenuIcon icon={Gauge} />
      <MonitorUptimeLabel verified={verified} />
    </ContextMenuItem>
  )
}

/**
 * A function's or site's context menu: Monitor uptime, with a domain to pick
 * and, on a domain already watched, its monitor's state.
 */
export function DomainMonitorContextSub({
  projectId,
  resourceType,
  resourceId,
}: {
  projectId: string
  resourceType: 'function' | 'site'
  resourceId: string
}) {
  const t = useT()
  if (!useMonitorShortcuts()) return null
  return (
    <ContextMenuSub>
      <ContextMenuSubTrigger>
        <ContextMenuIcon icon={Gauge} />
        {t('Monitor uptime')}
      </ContextMenuSubTrigger>
      <ContextMenuSubContent className="w-72">
        <DomainMonitorContextSubItems
          projectId={projectId}
          resourceType={resourceType}
          resourceId={resourceId}
        />
      </ContextMenuSubContent>
    </ContextMenuSub>
  )
}

/** Mounts when the submenu opens, so a list loads a row's domains only then. */
function DomainMonitorContextSubItems({
  projectId,
  resourceType,
  resourceId,
}: {
  projectId: string
  resourceType: 'function' | 'site'
  resourceId: string
}) {
  const t = useT()
  const { data, isLoading } = useQuery(
    resourceType === 'site'
      ? siteDomainsQueryOptions(projectId, resourceId, 0, 25, '')
      : functionDomainsQueryOptions(projectId, resourceId, 0, 25, ''),
  )
  if (isLoading) {
    return (
      <ContextMenuItem disabled>{t('Loading domains...')}</ContextMenuItem>
    )
  }
  const rules = (data?.rules ?? []).filter((rule) => !isSmtpRule(rule))
  if (rules.length === 0) {
    return (
      <ContextMenuItem disabled>
        {t('Add a domain to check its uptime.')}
      </ContextMenuItem>
    )
  }
  return rules.map((rule) => (
    <DomainUptimeContextMenuItem
      key={rule.$id}
      projectId={projectId}
      rule={rule}
    />
  ))
}

/** One domain in Monitor uptime: its monitor, or Create monitor on it. */
function DomainUptimeContextMenuItem({
  projectId,
  rule,
}: {
  projectId: string
  rule: Models.ProxyRule
}) {
  const t = useT()
  const navigate = useNavigate()
  const domain = useDomainMonitor(rule)
  if (!domain) return null
  const { monitor, create, verified } = domain

  if (monitor) {
    return (
      <ContextMenuItem
        onSelect={() =>
          void navigate({
            to: '/projects/$projectId/monitors/$monitorId',
            params: { projectId, monitorId: monitor.$id },
          })
        }
      >
        <span className="min-w-0 flex-1 truncate">{rule.domain}</span>
        <StatusPill status={ruleState(monitor)} className="shrink-0" />
      </ContextMenuItem>
    )
  }
  return (
    <ContextMenuItem
      disabled={!create || !verified}
      onSelect={() => create && openDialogAfterOverlayCloses(create)}
    >
      <span className="flex min-w-0 flex-col">
        <span className="truncate">{rule.domain}</span>
        {!verified && (
          <span className="text-[12px] text-muted-foreground">
            {t('Verify the domain to monitor its uptime.')}
          </span>
        )}
      </span>
    </ContextMenuItem>
  )
}

function MonitorUptimeLabel({ verified }: { verified: boolean }) {
  const t = useT()
  if (verified) return <>{t('Monitor uptime')}</>
  return (
    <span className="flex flex-col">
      <span>{t('Monitor uptime')}</span>
      <span className="text-[12px] text-muted-foreground">
        {t('Verify the domain to monitor its uptime.')}
      </span>
    </span>
  )
}

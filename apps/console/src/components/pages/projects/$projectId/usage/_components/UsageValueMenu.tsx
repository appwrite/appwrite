import type { ReactNode } from 'react'
import {
  Ban,
  Copy,
  ExternalLink,
  Filter,
  FilterX,
  Shield,
  ShieldCheck,
  X,
} from 'lucide-react'
import {
  ContextMenu,
  ContextMenuContent,
  ContextMenuItem,
  ContextMenuLabel,
  ContextMenuSeparator,
  ContextMenuTrigger,
} from '@/components/ui/context-menu'
import { ContextMenuIcon } from '@/components/global/shared/ContextMenuIcon'
import { copyToClipboard, openInNewTab } from '@/lib/utils/context-menu'
import { buildFilterQueryString } from '@/lib/table-filters'
import { firewallAllowOnlyCountryQuery } from '@/lib/analytics/firewall-link'
import { firewallCreateQueryForUsageValue } from '@/lib/firewall/usage'
import type { UsageBreakdownFilterEntry } from '@/lib/usage/usage-resource-filters'
import { useT } from '@/lib/i18n/translate'
import { metricDefinition } from '@/lib/alerts/metrics'
import type { AlertMetric, AlertResourceType } from '@/lib/appwrite/monitors'
import { CreateMonitorMenuItem } from '../../monitors/_components/MonitorShortcuts'
import { useOptionalUsageFilters } from '../usage-filters-context'

/**
 * Right-click menu for a usage breakdown row, in a card or the "Show more"
 * drawer: filter by the value or exclude it, copy it, open a hostname, and
 * start a firewall rule matching it where the viewer can create one.
 */
export function UsageValueMenu({
  dimension,
  value,
  label,
  filters,
  firewallValue = value,
  onAddFilter,
  onFiltered,
  monitor,
  children,
}: {
  dimension: string
  /** The raw value the row stands for. */
  value: string
  /** What the row shows, for the menu title. */
  label: string
  /** Filters "Filter by this value" adds; null where the page cannot filter by the row. */
  filters: UsageBreakdownFilterEntry[] | null
  /** The value a firewall condition matches, when it differs (a country's ISO code). */
  firewallValue?: string
  onAddFilter?: (filters: UsageBreakdownFilterEntry[]) => void
  /** After a filter changes, so a drawer can close onto the filtered page. */
  onFiltered?: () => void
  /** The resource and metric a monitor from this row watches; none where the row is not a resource. */
  monitor?: {
    metric: AlertMetric
    resourceType: AlertResourceType
    resourceId: string
  } | null
  children: ReactNode
}) {
  const t = useT()
  const usage = useOptionalUsageFilters()

  // One plain value can be found among the applied filters and excluded.
  const single = filters?.length === 1 ? filters[0] : null
  const keys = usage ? Array.from(usage.filterMap.keys()) : []
  const applied = single
    ? keys.find(
        (key) =>
          key.c === single.dimension &&
          key.o === 'equal' &&
          key.v === single.value,
      )
    : undefined
  const excluded = single
    ? keys.some(
        (key) =>
          key.c === single.dimension &&
          key.o === 'notEqual' &&
          key.v === single.value,
      )
    : false

  const createRule = usage?.onCreateFirewallRule
  const blockQuery = createRule
    ? firewallCreateQueryForUsageValue(dimension, firewallValue)
    : null
  const isCountry = dimension === 'country'
  // Countries get both directions: block this one, or allow only this one.
  const allowOnlyQuery =
    createRule && isCountry
      ? firewallAllowOnlyCountryQuery(firewallValue)
      : null

  const filtered = (change: () => void) => {
    change()
    onFiltered?.()
  }

  return (
    <ContextMenu>
      <ContextMenuTrigger asChild>{children}</ContextMenuTrigger>
      <ContextMenuContent className="w-60">
        <ContextMenuLabel className="truncate text-[11px] font-normal text-muted-foreground">
          {label}
        </ContextMenuLabel>
        {filters && onAddFilter ? (
          <>
            {applied && usage ? (
              <ContextMenuItem
                onSelect={() => filtered(() => usage.onRemoveFilter(applied))}
              >
                <ContextMenuIcon icon={X} />
                {t('Remove filter')}
              </ContextMenuItem>
            ) : (
              <ContextMenuItem
                onSelect={() => filtered(() => onAddFilter(filters))}
              >
                <ContextMenuIcon icon={Filter} />
                {t('Filter by this value')}
              </ContextMenuItem>
            )}
            {single && usage && !applied && !excluded ? (
              <ContextMenuItem
                onSelect={() =>
                  filtered(() =>
                    usage.onApplyFilter(
                      { c: single.dimension, o: 'notEqual', v: single.value },
                      buildFilterQueryString(
                        'notEqual',
                        single.dimension,
                        single.value,
                      ),
                    ),
                  )
                }
              >
                <ContextMenuIcon icon={FilterX} />
                {t('Exclude this value')}
              </ContextMenuItem>
            ) : null}
            <ContextMenuSeparator />
          </>
        ) : null}
        <ContextMenuItem onSelect={() => copyToClipboard('Value', value)}>
          <ContextMenuIcon icon={Copy} />
          {t('Copy value')}
        </ContextMenuItem>
        {dimension === 'hostname' ? (
          <ContextMenuItem onSelect={() => openInNewTab(`https://${value}`)}>
            <ContextMenuIcon icon={ExternalLink} />
            {t('Open in new tab')}
          </ContextMenuItem>
        ) : null}
        {monitor ? (
          <CreateMonitorMenuItem
            fields={{
              ...monitor,
              name: `${t(metricDefinition(monitor.metric).label)} · ${label}`,
            }}
          />
        ) : null}
        {createRule && (blockQuery || allowOnlyQuery) ? (
          <>
            <ContextMenuSeparator />
            {blockQuery ? (
              <ContextMenuItem onSelect={() => createRule(blockQuery)}>
                <ContextMenuIcon
                  icon={isCountry || dimension === 'ip' ? Ban : Shield}
                />
                {isCountry
                  ? t('Block this country')
                  : dimension === 'ip'
                    ? t('Block this IP')
                    : t('Create firewall rule')}
              </ContextMenuItem>
            ) : null}
            {allowOnlyQuery ? (
              <ContextMenuItem onSelect={() => createRule(allowOnlyQuery)}>
                <ContextMenuIcon icon={ShieldCheck} />
                {t('Allow only this country')}
              </ContextMenuItem>
            ) : null}
          </>
        ) : null}
      </ContextMenuContent>
    </ContextMenu>
  )
}

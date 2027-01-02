import { useCallback, useEffect, useMemo, useState } from 'react'
import { useNavigate } from '@tanstack/react-router'
import type { DateRange } from 'react-day-picker'
import { differenceInHours } from 'date-fns'
import { AlertTriangle, Download } from 'lucide-react'
import { ANALYTICS_PRODUCT_ICON } from '@/lib/analytics/product-icon'
import { propertyType } from '@/lib/analytics-wizard/property-types'
import { Button } from '@/components/ui/button'
import { InstallTrackingDialog } from '../_components/InstallTrackingDialog'
import { ServiceHeader } from '@/components/pages/projects/$projectId/shared/ServiceHeader'
import { EmptyState } from '@/components/global/shared/EmptyState'
import { FiltersPopover } from '@/components/global/shared/FiltersPopover'
import { DateRangePicker } from '@/components/global/shared/DateRangePicker'
import { UsageChartIntervalToggle } from '../../overview/UsageChartIntervalToggle'
import { useT } from '@/lib/i18n/translate'
import { AnalyticsPropertyType, type Models } from '@appwrite.io/console'
import {
  ANALYTICS_CHART_INTERVALS,
  analyticsRangeKey,
  DEFAULT_ANALYTICS_CHART_INTERVAL,
  DEFAULT_ANALYTICS_COMPARE_MODE,
  getComparisonAnalyticsRange,
  getDefaultAnalyticsRange,
  getPreviousAnalyticsRange,
  resolveAnalyticsChartInterval,
  toAnalyticsRange,
  useAnalyticsEvents,
  useAnalyticsImportedSince,
  useAnalyticsProperty,
  useAnalyticsLinkedSite,
  useAnalyticsReleases,
  useAnalyticsStats,
  getLast24HoursAnalyticsRange,
  ANALYTICS_APP_VERSION_PROP,
  useOrganizationScopes,
  useRefreshAnalyticsProperty,
  useProject,
  type AnalyticsChartInterval,
  type AnalyticsCompareMode,
} from '@/lib/react-query/hooks'
import { normalizeUsageDateRangeSelection } from '@/lib/usage/usage-date-range'
import {
  ANALYTICS_DATE_RANGE_PRESET_GROUPS,
  findMatchingUsageDateRangePreset,
  getUsageDateRangePresetByValue,
} from '@/lib/usage/usage-date-range-presets'
import { useConsoleProfile } from '@/hooks/use-console-profile'
import { useAnalyticsChartPrefs } from '@/hooks/use-analytics-chart-prefs'
import {
  canCreateAnalyticsProperty,
  canWriteRules,
} from '@/lib/console-access-checks'
import { isCloudProfile } from '@/lib/console-profiles'
import { AnalyticsOverview } from '../_components/AnalyticsOverview'
import {
  PropertyHeaderLive,
  PropertyHeaderTitle,
  usePropertyTabs,
} from '../_components/PropertyHeader'
import { ExportMenu } from '../_components/ExportMenu'
import { InstallsPanel } from '../_components/InstallsPanel'
import { PushPanel } from '../_components/PushPanel'
import type { AnalyticsChartMetric } from '../_components/AnalyticsOverview'
import {
  BotsPanel,
  EventPropertiesPanel,
  LocationsPanel,
  ModelsPanel,
  PagesPanel,
  TechnologyPanel,
  TrafficSourcesPanel,
  UsersPanel,
  useModelTabs,
  useShowUsersPanel,
} from '../_components/DimensionPanels'
import { EventsPanel } from '../_components/EventsPanel'
import { GoalSummary, GoalsPanel } from '../_components/GoalsPanel'
import { SaveGoal } from '../_components/SaveGoal'
import { Releases } from '../_components/Releases'
import { VersionFilter } from '../_components/VersionFilter'
import { TrafficSplit } from '../_components/TrafficSplit'
import { CompareControl, compareModeLabel } from '../_components/CompareControl'
import {
  AnalyticsFiltersProvider,
  AnalyticsGoalProvider,
  AnalyticsValueMenuProvider,
  type AnalyticsFiltersContextValue,
} from '../_components/analytics-filters-context'
import {
  analyticsFilterColumns,
  analyticsFiltersFromMap,
  analyticsPropFilterAttribute,
  equalFilterEntry,
  trafficKindFilterEntry,
  trafficKindOfFilterKey,
  type AnalyticsTrafficKind,
  sanitizeAnalyticsFilterMap,
} from '@/lib/analytics/analytics-filters'
import {
  mapToQueryParam,
  queryParamToMap,
  withFilter,
  type FilterMap,
} from '@/lib/table-filters'

export type PropertyDetailInitialData = {
  property: Models.AnalyticsProperty
  stats?: Models.AnalyticsMetric
  events?: { events: Models.AnalyticsMetric[]; total: number }
  series?: { points: Models.AnalyticsMetric[]; total: number }
}

interface ViewProps {
  projectId: string
  propertyId: string
  /** Overview (the dashboard) or, for apps, Releases. */
  tab?: 'overview' | 'releases'
  onBack?: () => void
  initialData?: PropertyDetailInitialData
  /** Encoded `FilterMap` from the URL `?query=` param. */
  filterQuery?: string
  onFilterQueryChange?: (query: string | undefined) => void
  /** Selected goal from `?goal=`. */
  goalId?: string | null
  onGoalChange?: (goalId: string | null) => void
}

/** Ranges this short read better hourly; longer ones default to daily. */
const HOURLY_DEFAULT_MAX_HOURS = 72

type DateSelection = { dateRange: DateRange; presetId: string | null }

type DimensionPanel =
  | 'sources'
  | 'split'
  | 'pages'
  | 'locations'
  | 'technology'
  | 'bots'
  | 'users'
  | 'eventProps'
  | 'models'
  | 'installs'
  | 'push'
  | 'releases'

const HUMANS_ONLY = trafficKindFilterEntry('human')
const MOBILE_DEFAULT_FILTER_QUERY = mapToQueryParam(
  new Map([[HUMANS_ONLY.key, HUMANS_ONLY.query]]),
)
const NO_FILTERS_QUERY = encodeURIComponent('[]')
const VERSION_ATTRIBUTE = analyticsPropFilterAttribute(
  ANALYTICS_APP_VERSION_PROP,
)

// Overview, custom events, users and event properties apply to every type. Mobile
// apps have no referrers or crawlers, but do have test devices; agents only
// send their own events.
const PANELS_BY_TYPE: Record<
  AnalyticsPropertyType,
  ReadonlySet<DimensionPanel>
> = {
  [AnalyticsPropertyType.Web]: new Set([
    'sources',
    'split',
    'pages',
    'locations',
    'technology',
    'bots',
    'users',
    'eventProps',
  ]),
  [AnalyticsPropertyType.Mobile]: new Set([
    'installs',
    'split',
    'push',
    'releases',
    'pages',
    'locations',
    'technology',
    'users',
    'eventProps',
  ]),
  [AnalyticsPropertyType.Agent]: new Set(['models', 'users', 'eventProps']),
}

function defaultIntervalForRange(dateRange: DateRange): AnalyticsChartInterval {
  if (!dateRange.from || !dateRange.to) return DEFAULT_ANALYTICS_CHART_INTERVAL
  return differenceInHours(dateRange.to, dateRange.from) <=
    HOURLY_DEFAULT_MAX_HOURS
    ? '1h'
    : '1d'
}

export function View({
  projectId,
  propertyId,
  tab = 'overview',
  onBack,
  initialData,
  filterQuery,
  onFilterQueryChange,
  goalId = null,
  onGoalChange,
}: ViewProps) {
  const t = useT()
  const navigate = useNavigate()
  const [goalEventName, setGoalEventName] = useState<string | null>(null)
  const [installOpen, setInstallOpen] = useState(false)

  // Install nudge: unfiltered events in the last 24 hours, independent of
  // the selected range and filters. Shown only once that's known to be zero
  // (never while loading), and not for disabled properties.
  const last24h = useMemo(() => getLast24HoursAnalyticsRange(), [])
  const { stats: last24hStats } = useAnalyticsStats(
    projectId,
    propertyId,
    last24h,
  )
  const [filtersOpen, setFiltersOpen] = useState(false)

  const { property: propertyFromHook, isLoading: propertyLoading } =
    useAnalyticsProperty(projectId, propertyId)
  const property = propertyFromHook ?? initialData?.property
  const resolvedType = propertyType(property)
  const isMobile = resolvedType === AnalyticsPropertyType.Mobile
  // Overview and Releases are this page; Settings is its own (settings/View.tsx).
  const tabs = usePropertyTabs(projectId, propertyId, {
    type: property ? resolvedType : undefined,
    query: filterQuery,
  })
  const onReleases = tab === 'releases'

  // ── Filters ──
  // Same model as Usage: a FilterMap encoded in the URL. Clicking a row in
  // any card adds an `equal` filter; the popover edits the rest.
  // Play tests every app upload on cloud devices, so apps open on humans only;
  // an explicit empty list in the URL is the user turning that off.
  const effectiveFilterQuery =
    filterQuery ?? (isMobile ? MOBILE_DEFAULT_FILTER_QUERY : undefined)
  const filterMap = useMemo(
    () => sanitizeAnalyticsFilterMap(queryParamToMap(effectiveFilterQuery)),
    [effectiveFilterQuery],
  )
  const filters = useMemo(() => analyticsFiltersFromMap(filterMap), [filterMap])
  const filterColumns = useMemo(
    () => analyticsFilterColumns(filters),
    [filters],
  )

  const commitFilterMap = useCallback(
    (next: FilterMap) => {
      const sanitized = sanitizeAnalyticsFilterMap(next)
      onFilterQueryChange?.(
        sanitized.size > 0
          ? mapToQueryParam(sanitized)
          : isMobile
            ? NO_FILTERS_QUERY
            : undefined,
      )
    },
    [onFilterQueryChange, isMobile],
  )

  const filtersContext = useMemo((): AnalyticsFiltersContextValue => {
    const findEqual = (attribute: string, value: string) => {
      for (const key of filterMap.keys()) {
        if (key.c === attribute && key.o === 'equal' && key.v === value) {
          return key
        }
      }
      return undefined
    }
    let trafficKind: AnalyticsTrafficKind | null = null
    for (const key of filterMap.keys()) {
      trafficKind = trafficKindOfFilterKey(key) ?? trafficKind
    }
    return {
      filterMap,
      filters,
      trafficKind,
      toggleTrafficKind: (kind) => {
        const next = new Map(filterMap)
        // At most one humans/bots filter at a time.
        for (const key of next.keys()) {
          if (trafficKindOfFilterKey(key)) next.delete(key)
        }
        if (kind !== trafficKind) {
          if (kind === 'human') {
            // A bot category or agent filter would leave humans empty.
            for (const key of next.keys()) {
              if (key.c === 'botCategory' || key.c === 'botName')
                next.delete(key)
            }
          }
          const entry = trafficKindFilterEntry(kind)
          next.set(entry.key, entry.query)
        }
        commitFilterMap(next)
      },
      isFilterActive: (attribute, value) => !!findEqual(attribute, value),
      addEqualFilter: (attribute, value) => {
        const next = new Map(filterMap)
        const existing = findEqual(attribute, value)
        if (existing) {
          // Clicking an active value again removes it.
          next.delete(existing)
        } else {
          // One `equal` per attribute: clicking another country switches to
          // it rather than AND-ing two countries into an empty result.
          for (const key of next.keys()) {
            if (key.c === attribute && key.o === 'equal') next.delete(key)
            // Picking a bot type or agent ends "humans only".
            if (
              (attribute === 'botCategory' || attribute === 'botName') &&
              trafficKindOfFilterKey(key) === 'human'
            ) {
              next.delete(key)
            }
          }
          const entry = equalFilterEntry(attribute, value)
          next.set(entry.key, entry.query)
        }
        commitFilterMap(next)
      },
      onApplyFilter: (key, queryStr, replaceKey) => {
        commitFilterMap(withFilter(filterMap, key, queryStr, replaceKey))
      },
      onRemoveFilter: (key) => {
        const next = new Map(filterMap)
        next.delete(key)
        commitFilterMap(next)
      },
      onClearAllFilters: () => commitFilterMap(new Map()),
      onApplySavedFilterQuery: (queryParam) =>
        commitFilterMap(queryParamToMap(queryParam)),
    }
  }, [filterMap, filters, commitFilterMap])
  const [activeSeries, setActiveSeries] =
    useState<AnalyticsChartMetric>('visitors')

  // ── Date range + interval ──
  // The picker speaks react-day-picker's DateRange; the query layer speaks
  // concrete ISO bounds. The preset id is kept so rolling windows ("Last 24
  // hours") can be re-anchored to now on refresh.
  //
  // Both start from the user's saved analytics prefs (one setting for every
  // property, separate from the usage range) and are saved back on change.
  //
  // "All time" starts on the day the property was created, or earlier once
  // imported history is found. The loader resolves a saved "All time" with the
  // creation date, so first-paint query keys match.
  const propertyCreatedAt = property?.$createdAt
  const importedSince = useAnalyticsImportedSince(
    projectId,
    propertyId,
    propertyCreatedAt,
  )
  const allTimeStart = importedSince ?? propertyCreatedAt
  const presetContext = useMemo(
    () => ({ since: allTimeStart ? new Date(allTimeStart) : undefined }),
    [allTimeStart],
  )
  const chartPrefs = useAnalyticsChartPrefs(presetContext)
  const [dateSelection, setDateSelection] = useState<DateSelection>(() => ({
    dateRange: chartPrefs.initial.dateRange,
    presetId: chartPrefs.initial.presetId,
  }))
  const [chartInterval, setChartInterval] = useState<AnalyticsChartInterval>(
    chartPrefs.initial.interval,
  )
  const { dateRange, presetId } = dateSelection

  // A saved "All time" read before the property loaded falls back to today;
  // re-anchor it once the creation date, or earlier imported history, is known.
  useEffect(() => {
    if (presetId !== 'all' || !presetContext.since) return
    const preset = getUsageDateRangePresetByValue('all')
    if (!preset) return
    const next = preset.getRange(presetContext)
    if (next.from.getTime() === dateRange.from?.getTime()) return
    setDateSelection({ dateRange: next, presetId })
  }, [presetId, presetContext, dateRange.from])

  const savePrefs = chartPrefs.save
  useEffect(() => {
    savePrefs({ dateRange, presetId, interval: chartInterval })
  }, [savePrefs, dateRange, presetId, chartInterval])

  const range = useMemo(
    () => toAnalyticsRange(dateRange) ?? getDefaultAnalyticsRange(),
    [dateRange],
  )
  // A sideways trackpad or touch swipe over the chart brush, tab bars or
  // tables would otherwise fire the browser's swipe-back navigation.
  useEffect(() => {
    const root = document.documentElement
    const previous = root.style.overscrollBehaviorX
    root.style.overscrollBehaviorX = 'none'
    return () => {
      root.style.overscrollBehaviorX = previous
    }
  }, [])

  const showUsersPanel = useShowUsersPanel(
    { projectId, propertyId, range },
    filters,
  )
  const panels = PANELS_BY_TYPE[resolvedType]
  const modelTabs = useModelTabs(
    { projectId, propertyId, range },
    filters,
    panels.has('models'),
  )

  // ── Releases (mobile) ──
  // Without the version filter itself, or picking a version would hide the rest.
  const releaseFilters = useMemo(
    () => filters.filter((filter) => filter.attribute !== VERSION_ATTRIBUTE),
    [filters],
  )
  const filteredVersion =
    [...filterMap.keys()]
      .filter((key) => key.c === VERSION_ATTRIBUTE && key.o === 'equal')
      .map((key) => String(key.v))[0] ?? null
  const { releases, isLoading: releasesLoading } = useAnalyticsReleases(
    projectId,
    propertyId,
    range,
    releaseFilters,
    panels.has('releases') && onReleases,
  )
  // Read back to the property's creation, so a version shipped before the
  // range keeps its first-seen date and its place in the release order. Only the
  // humans filter (which drops test devices) applies: a country or screen filter
  // would otherwise reorder releases and move their markers.
  const historyFilters = useMemo(
    () => filters.filter((filter) => filter.attribute === 'trafficType'),
    [filters],
  )
  const historyRange = useMemo(
    () => ({
      startAt:
        propertyCreatedAt &&
        new Date(propertyCreatedAt).getTime() <
          new Date(range.startAt).getTime()
          ? new Date(propertyCreatedAt).toISOString()
          : range.startAt,
      endAt: range.endAt,
    }),
    [propertyCreatedAt, range],
  )
  const { releases: releaseHistory } = useAnalyticsReleases(
    projectId,
    propertyId,
    historyRange,
    historyFilters,
    panels.has('releases'),
  )
  const { stats: releaseStats } = useAnalyticsStats(
    projectId,
    panels.has('releases') && onReleases ? propertyId : null,
    range,
    releaseFilters,
  )

  // A release row opens the Overview on that version, with the other filters.
  const openVersion = useCallback(
    (version: string) => {
      const next = new Map(filterMap)
      for (const key of next.keys()) {
        if (key.c === VERSION_ATTRIBUTE && key.o === 'equal') next.delete(key)
      }
      const entry = equalFilterEntry(VERSION_ATTRIBUTE, version)
      next.set(entry.key, entry.query)
      navigate({
        to: '/projects/$projectId/analytics/$propertyId',
        params: { projectId, propertyId },
        search: { query: mapToQueryParam(sanitizeAnalyticsFilterMap(next)) },
      })
    },
    [filterMap, navigate, projectId, propertyId],
  )

  // Hourly buckets are capped at 31 days and daily buckets need more than a
  // day, same rules as the Usage charts.
  const resolvedInterval = resolveAnalyticsChartInterval(
    chartInterval,
    dateRange,
  )

  const handleDateRangeChange = useCallback(
    (next: DateRange | undefined) => {
      const normalized = normalizeUsageDateRangeSelection(next)
      if (!normalized?.from) return
      const nextRange: DateRange = {
        from: normalized.from,
        to: normalized.to ?? normalized.from,
      }
      const nextKey = toAnalyticsRange(nextRange)
      if (nextKey && analyticsRangeKey(nextKey) === analyticsRangeKey(range)) {
        return
      }
      setDateSelection({
        dateRange: nextRange,
        presetId:
          findMatchingUsageDateRangePreset(nextRange, presetContext)?.value ??
          null,
      })
      setChartInterval(defaultIntervalForRange(nextRange))
    },
    [range, presetContext],
  )

  // ── Comparison ──
  const [compareMode, setCompareMode] = useState<AnalyticsCompareMode>(
    DEFAULT_ANALYTICS_COMPARE_MODE,
  )
  const [customCompareDateRange, setCustomCompareDateRange] = useState<
    DateRange | undefined
  >(undefined)
  const customCompareRange = useMemo(
    () => toAnalyticsRange(customCompareDateRange) ?? null,
    [customCompareDateRange],
  )
  const comparisonRange = useMemo(
    () => getComparisonAnalyticsRange(range, compareMode, customCompareRange),
    [range, compareMode, customCompareRange],
  )

  const handleCompareModeChange = useCallback(
    (mode: AnalyticsCompareMode) => {
      // Seed a custom comparison with the previous period so the chart has
      // something to show until the user picks their own window.
      if (mode === 'custom' && !customCompareDateRange) {
        const previous = getPreviousAnalyticsRange(range)
        setCustomCompareDateRange({
          from: new Date(previous.startAt),
          to: new Date(previous.endAt),
        })
      }
      setCompareMode(mode)
    },
    [customCompareDateRange, range],
  )

  const handleCustomCompareDateRangeChange = useCallback(
    (next: DateRange | undefined) => {
      const normalized = normalizeUsageDateRangeSelection(next)
      if (!normalized?.from) return
      setCustomCompareDateRange({
        from: normalized.from,
        to: normalized.to ?? normalized.from,
      })
    },
    [],
  )

  const { refresh, isRefreshing } = useRefreshAnalyticsProperty(
    projectId,
    propertyId,
  )

  const handleRefresh = useCallback(() => {
    // Re-anchor a preset (e.g. rolling "Last 24 hours") to now. When that
    // moves the window, the new query keys fetch on their own; refetching the
    // old keys as well would just be wasted requests.
    const preset = presetId ? getUsageDateRangePresetByValue(presetId) : null
    if (preset) {
      const nextRange = preset.getRange(presetContext)
      const nextKey = toAnalyticsRange(nextRange)
      if (nextKey && analyticsRangeKey(nextKey) !== analyticsRangeKey(range)) {
        setDateSelection({ dateRange: nextRange, presetId })
        return
      }
    }
    void refresh()
  }, [presetId, presetContext, range, refresh])

  // ── Permissions ──
  const showNoRecentEventsBanner =
    !!property &&
    property.enabled !== false &&
    last24hStats !== undefined &&
    last24hStats.events === 0

  const { project } = useProject(projectId)
  const { features } = useConsoleProfile()
  const { access } = useOrganizationScopes(project?.teamId)

  // "Create firewall rule" on values: only when the property's domain is
  // served by an Appwrite Site and the viewer can write firewall rules
  // (Cloud only, like the Firewall product).
  const canCreateFirewallRule =
    isCloudProfile() && canWriteRules(access, features)
  const { siteId: linkedSiteId } = useAnalyticsLinkedSite(
    projectId,
    property?.domain,
    canCreateFirewallRule,
  )
  const valueMenuContext = useMemo(
    () => ({
      projectId,
      firewallSiteId: canCreateFirewallRule ? linkedSiteId : null,
    }),
    [projectId, canCreateFirewallRule, linkedSiteId],
  )

  // Loader-prefetched data is only valid for the window the page opened with
  // (the saved prefs range, same as the loader read) and no filters.
  const initialRangeKey = useMemo(
    () =>
      analyticsRangeKey(
        toAnalyticsRange(chartPrefs.initial.dateRange) ??
          getDefaultAnalyticsRange(),
      ),
    [chartPrefs.initial],
  )
  const isDefaultRange =
    filters.length === 0 && analyticsRangeKey(range) === initialRangeKey

  // ── Events ──
  const { events: eventsFromHook, isLoading: eventsLoading } =
    useAnalyticsEvents(
      projectId,
      onReleases ? null : propertyId,
      range,
      undefined,
      filters,
    )
  const events = useMemo(() => {
    if (eventsFromHook.length > 0) return eventsFromHook
    if (isDefaultRange) return initialData?.events?.events ?? []
    return []
  }, [eventsFromHook, isDefaultRange, initialData])

  const canWrite = canCreateAnalyticsProperty(access, features)
  const goalContext = useMemo(
    () => ({
      goalId,
      selectGoal: (next: string | null) => onGoalChange?.(next),
      addGoalForEvent: canWrite ? setGoalEventName : null,
    }),
    [goalId, onGoalChange, canWrite],
  )

  // Custom events and goals close the page on web and mobile alike: a new site
  // or app has none yet, and the empty state carries the how-to CTA, while the
  // automatic cards above have data from the first visit or install.
  const eventsPanel = (
    <EventsPanel
      projectId={projectId}
      propertyId={propertyId}
      range={range}
      events={events}
      isLoading={eventsLoading}
      property={property}
      onOpenSetup={() => setInstallOpen(true)}
    />
  )

  const breakdownCount = [...panels].filter(
    (panel) =>
      panel !== 'users' &&
      panel !== 'eventProps' &&
      panel !== 'models' &&
      panel !== 'installs' &&
      panel !== 'push' &&
      panel !== 'releases',
  ).length

  if (!property && !propertyLoading) {
    return (
      <div className="flex flex-col">
        <ServiceHeader
          title={t('Analytics')}
          showFilters={false}
          fullWidthBorder
          fullWidth
        />
        <div className="mx-auto w-full max-w-7xl flex-1 px-4 py-4 sm:px-6">
          <EmptyState
            icon={ANALYTICS_PRODUCT_ICON}
            title={t('Property not found')}
            description={t('This analytics property no longer exists.')}
            variant="card"
            iconSize="md"
          />
        </div>
      </div>
    )
  }

  return (
    // The provider wraps the header too: the toolbar's export reads filters.
    <AnalyticsFiltersProvider value={filtersContext}>
      <AnalyticsValueMenuProvider value={valueMenuContext}>
        <AnalyticsGoalProvider value={goalContext}>
          <div className="flex flex-col">
            <ServiceHeader
              title={
                <PropertyHeaderTitle
                  projectId={projectId}
                  propertyId={propertyId}
                  property={property}
                  onBack={onBack}
                />
              }
              titleRightContent={
                <PropertyHeaderLive
                  projectId={projectId}
                  propertyId={propertyId}
                  property={property}
                />
              }
              tabs={tabs}
              activeTab={tab}
              // Toolbar laid out like the other detail views: Filters on the
              // start side; time controls before Refresh. Releases compares
              // versions, not periods, and has nothing to export.
              showFilters
              filterTrigger={
                <FiltersPopover
                  open={filtersOpen}
                  onOpenChange={setFiltersOpen}
                  columns={filterColumns}
                  filterMap={filterMap}
                  onRemoveFilter={filtersContext.onRemoveFilter}
                  onClearAll={filtersContext.onClearAllFilters}
                  onApplyFilter={filtersContext.onApplyFilter}
                  resourceLabel="analytics"
                  filterScope="analytics.property"
                  onApplyQuery={filtersContext.onApplySavedFilterQuery}
                  teamId={project?.teamId}
                />
              }
              rightContent={
                panels.has('releases') && !onReleases ? (
                  <VersionFilter releases={releaseHistory} />
                ) : undefined
              }
              beforeRefreshButtons={
                <>
                  <UsageChartIntervalToggle
                    value={resolvedInterval}
                    onValueChange={(next) => {
                      if (next === '1h' || next === '1d') setChartInterval(next)
                    }}
                    dateRange={dateRange}
                    allowedIntervals={ANALYTICS_CHART_INTERVALS}
                    className="h-9"
                  />
                  <DateRangePicker
                    dateRange={dateRange}
                    onDateRangeChange={handleDateRangeChange}
                    presetId={presetId}
                    presetGroups={ANALYTICS_DATE_RANGE_PRESET_GROUPS}
                    presetContext={presetContext}
                    className="h-9 shrink-0"
                  />
                  {onReleases ? null : (
                    <CompareControl
                      mode={compareMode}
                      onModeChange={handleCompareModeChange}
                      customDateRange={customCompareDateRange}
                      onCustomDateRangeChange={
                        handleCustomCompareDateRangeChange
                      }
                      comparisonRange={comparisonRange}
                    />
                  )}
                </>
              }
              showRefresh
              onRefresh={handleRefresh}
              isRefreshing={isRefreshing}
              afterRefreshButtons={
                onReleases ? undefined : (
                  <ExportMenu
                    projectId={projectId}
                    property={property}
                    range={range}
                    interval={resolvedInterval}
                    comparisonRange={comparisonRange}
                    compareLabel={
                      comparisonRange ? t(compareModeLabel(compareMode)) : null
                    }
                  />
                )
              }
              showToolbarBottomBorder
              fullWidthBorder
              fullWidth
            />

            <div className="flex-1">
              {/* No events in the last 24 hours: tracking is probably not (or no
              longer) installed. The install CTA lives here, not in the header. */}
              {showNoRecentEventsBanner ? (
                <div className="flex flex-wrap items-center gap-3 border-b border-amber-500/30 bg-amber-500/10 px-4 py-3 sm:px-6">
                  <AlertTriangle
                    className="h-4 w-4 shrink-0 text-amber-600 dark:text-amber-400"
                    aria-hidden
                  />
                  <div className="min-w-0 flex-1">
                    <p className="text-[13px] font-medium text-amber-900 dark:text-amber-200">
                      {t('No events in the last 24 hours')}
                    </p>
                    <p className="text-[12px] text-amber-900/80 dark:text-amber-200/80">
                      {t(
                        'Tracking may not be installed yet, or it stopped sending. Add the snippet to your app and load a page.',
                      )}
                    </p>
                  </div>
                  <Button
                    size="sm"
                    variant="outline"
                    className="h-8 shrink-0 gap-1.5 border-amber-500/40 bg-background/60 text-[12px] hover:bg-background"
                    onClick={() => setInstallOpen(true)}
                  >
                    <Download className="h-3.5 w-3.5" />
                    {t('Install tracking')}
                  </Button>
                </div>
              ) : null}
              {onReleases && isMobile ? (
                <Releases
                  projectId={projectId}
                  propertyId={propertyId}
                  range={range}
                  interval={resolvedInterval}
                  filters={releaseFilters}
                  releases={releases}
                  history={releaseHistory}
                  activeUsers={releaseStats?.visitors}
                  isLoading={releasesLoading}
                  filteredVersion={filteredVersion}
                  onOpenVersion={openVersion}
                />
              ) : (
                <>
                  {/* Full-width traffic overview, same layout as Firewall. */}
                  <AnalyticsOverview
                    projectId={projectId}
                    propertyId={propertyId}
                    dateRange={dateRange}
                    onDateRangeChange={handleDateRangeChange}
                    range={range}
                    interval={resolvedInterval}
                    activeSeries={activeSeries}
                    onActiveSeriesChange={setActiveSeries}
                    fallbackStats={
                      isDefaultRange ? initialData?.stats : undefined
                    }
                    fallbackSeries={
                      isDefaultRange ? initialData?.series : undefined
                    }
                    compareMode={compareMode}
                    comparisonRange={comparisonRange}
                    onRefresh={handleRefresh}
                    showUsers={showUsersPanel}
                    type={resolvedType}
                    canAnnotate={canWrite}
                    releases={
                      panels.has('releases') ? releaseHistory : undefined
                    }
                  />

                  <div className="mx-auto w-full max-w-7xl space-y-4 px-4 py-6 sm:px-6">
                    <GoalSummary
                      projectId={projectId}
                      propertyId={propertyId}
                      range={range}
                    />
                    {/* Dimension breakdowns. Each panel requests only the dimension
                of its visible tab, and every card has a fixed body height
                so switching tabs never shifts the grid. */}
                    <div className="grid gap-4 lg:grid-cols-2">
                      {/* App lifecycle and push engagement, side by side: two
                  different stories from the mobile SDK's automatic events. */}
                      {panels.has('installs') ? (
                        <InstallsPanel
                          projectId={projectId}
                          propertyId={propertyId}
                          range={range}
                          interval={resolvedInterval}
                          comparisonRange={comparisonRange ?? null}
                          onOpenSetup={() => setInstallOpen(true)}
                        />
                      ) : null}
                      {panels.has('push') ? (
                        <PushPanel
                          projectId={projectId}
                          propertyId={propertyId}
                          range={range}
                          interval={resolvedInterval}
                          comparisonRange={comparisonRange ?? null}
                        />
                      ) : null}
                      {/* Channels, referrers and UTM campaigns in one card. */}
                      {panels.has('sources') ? (
                        <TrafficSourcesPanel
                          projectId={projectId}
                          propertyId={propertyId}
                          range={range}
                        />
                      ) : null}
                      {/* Humans vs bots, stretched to the sources card's height. */}
                      {panels.has('split') ? (
                        <TrafficSplit
                          projectId={projectId}
                          propertyId={propertyId}
                          range={range}
                          comparisonRange={comparisonRange}
                          compareLabel={t(compareModeLabel(compareMode))}
                        />
                      ) : null}
                      {panels.has('pages') ? (
                        <PagesPanel
                          projectId={projectId}
                          propertyId={propertyId}
                          range={range}
                          screens={
                            resolvedType === AnalyticsPropertyType.Mobile
                          }
                        />
                      ) : null}
                      {panels.has('locations') ? (
                        <LocationsPanel
                          projectId={projectId}
                          propertyId={propertyId}
                          range={range}
                          type={resolvedType}
                        />
                      ) : null}
                      {panels.has('technology') ? (
                        // With an odd panel count (mobile) it would sit alone on its row.
                        <div
                          className={
                            breakdownCount % 2 === 1
                              ? 'lg:col-span-2'
                              : 'contents'
                          }
                        >
                          <TechnologyPanel
                            projectId={projectId}
                            propertyId={propertyId}
                            range={range}
                            type={resolvedType}
                          />
                        </div>
                      ) : null}
                      {panels.has('bots') ? (
                        <BotsPanel
                          projectId={projectId}
                          propertyId={propertyId}
                          range={range}
                        />
                      ) : null}
                      {panels.has('models') && modelTabs.length > 0 ? (
                        <div className="lg:col-span-2">
                          <ModelsPanel
                            projectId={projectId}
                            propertyId={propertyId}
                            range={range}
                            tabs={modelTabs}
                          />
                        </div>
                      ) : null}
                      {panels.has('users') && showUsersPanel ? (
                        <UsersPanel
                          projectId={projectId}
                          propertyId={propertyId}
                          range={range}
                        />
                      ) : null}
                      {panels.has('eventProps') ? (
                        // Full width when it has no Users card beside it.
                        <div
                          className={
                            panels.has('users') && showUsersPanel
                              ? undefined
                              : 'lg:col-span-2'
                          }
                        >
                          <EventPropertiesPanel
                            projectId={projectId}
                            propertyId={propertyId}
                            range={range}
                          />
                        </div>
                      ) : null}
                      {eventsPanel}
                      <GoalsPanel
                        projectId={projectId}
                        propertyId={propertyId}
                        range={range}
                        onManage={() =>
                          navigate({
                            to: '/projects/$projectId/analytics/$propertyId/settings',
                            params: { projectId, propertyId },
                          })
                        }
                      />
                    </div>
                  </div>
                </>
              )}
            </div>

            {property ? (
              <InstallTrackingDialog
                open={installOpen}
                onOpenChange={setInstallOpen}
                projectId={projectId}
                property={property}
              />
            ) : null}
          </div>
          <SaveGoal
            open={goalEventName !== null}
            onOpenChange={(open) => !open && setGoalEventName(null)}
            projectId={projectId}
            propertyId={propertyId}
            eventName={goalEventName ?? undefined}
          />
        </AnalyticsGoalProvider>
      </AnalyticsValueMenuProvider>
    </AnalyticsFiltersProvider>
  )
}

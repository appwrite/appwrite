import { useMemo } from 'react'
import { AnalyticsPropertyType, type Models } from '@appwrite.io/console'
import { Badge } from '@/components/ui/badge'
import { DetailResourceHeaderTitle } from '@/components/global/shared/ResourceTitleSwitcher'
import type { Tab } from '@/components/pages/projects/$projectId/shared/ServiceHeader'
import { useT } from '@/lib/i18n/translate'
import {
  ANALYTICS_PROPERTY_TYPE_META,
  propertyType,
} from '@/lib/analytics-wizard/property-types'
import { LiveVisitors } from './LiveVisitors'

export type PropertyTabId = 'overview' | 'releases' | 'settings'

/**
 * The property's tabs as routes, like Sites and Functions: each tab is its
 * own page with its own loader, so the URL keeps the tab on reload and share.
 * Releases is for apps only. The filters (`?query=`) go along, so Overview and
 * Releases show the same slice of traffic.
 */
export function usePropertyTabs(
  projectId: string,
  propertyId: string,
  { type, query }: { type: AnalyticsPropertyType | undefined; query?: string },
): Tab[] {
  const t = useT()
  return useMemo(() => {
    const params = { projectId, propertyId }
    const search = query ? { query } : undefined
    return [
      {
        id: 'overview',
        label: t('Overview'),
        to: '/projects/$projectId/analytics/$propertyId',
        params,
        search,
      },
      ...(type === AnalyticsPropertyType.Mobile
        ? [
            {
              id: 'releases',
              label: t('Releases'),
              to: '/projects/$projectId/analytics/$propertyId/releases',
              params,
              search,
            },
          ]
        : []),
      {
        id: 'settings',
        label: t('Settings'),
        to: '/projects/$projectId/analytics/$propertyId/settings',
        params,
        search,
      },
    ]
  }, [projectId, propertyId, type, query, t])
}

/**
 * Same title as every other detail view (functions, sites, topics, users):
 * back, a switcher to jump between properties, and the ID. Shared by the
 * property's tabs so the header doesn't change between them.
 */
export function PropertyHeaderTitle({
  projectId,
  propertyId,
  property,
  onBack,
}: {
  projectId: string
  propertyId: string
  property: Models.AnalyticsProperty | undefined
  onBack?: () => void
}) {
  const t = useT()
  return (
    <div className="flex min-w-0 items-center gap-2">
      <DetailResourceHeaderTitle
        kind="analyticsProperty"
        label={property?.name || t('Property')}
        resourceId={propertyId}
        projectId={projectId}
        back={
          onBack
            ? { onClick: onBack, 'aria-label': t('Back to analytics') }
            : undefined
        }
      />
      {property && (
        <Badge variant="outline" className="shrink-0 text-[10px]">
          {t(ANALYTICS_PROPERTY_TYPE_META[propertyType(property)].label)}
        </Badge>
      )}
      {property && !property.enabled && (
        <Badge variant="warning" className="shrink-0 text-[10px]">
          {t('Disabled')}
        </Badge>
      )}
    </div>
  )
}

/** "N online", next to the title on every tab. */
export function PropertyHeaderLive({
  projectId,
  propertyId,
  property,
}: {
  projectId: string
  propertyId: string
  property: Models.AnalyticsProperty | undefined
}) {
  return (
    <LiveVisitors
      projectId={projectId}
      propertyId={propertyId}
      enabled={property?.enabled !== false}
      mobile={propertyType(property) === AnalyticsPropertyType.Mobile}
    />
  )
}

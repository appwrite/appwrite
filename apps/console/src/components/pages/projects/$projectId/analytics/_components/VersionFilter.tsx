import { ChevronDown, Tag } from 'lucide-react'
import { cn } from '@/lib/utils'
import { useT } from '@/lib/i18n/translate'
import { Button } from '@/components/ui/button'
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuLabel,
  DropdownMenuRadioGroup,
  DropdownMenuRadioItem,
  DropdownMenuSeparator,
  DropdownMenuTrigger,
} from '@/components/ui/dropdown-menu'
import { analyticsPropFilterAttribute } from '@/lib/analytics/analytics-filters'
import {
  ANALYTICS_APP_VERSION_PROP,
  type AnalyticsRelease,
} from '@/lib/react-query/hooks'
import { useAnalyticsFilters } from './analytics-filters-context'

const ALL_VERSIONS = ''
const VERSION_ATTRIBUTE = analyticsPropFilterAttribute(
  ANALYTICS_APP_VERSION_PROP,
)

/**
 * Narrows the page to one app version. It is the `props.appVersion` equal
 * filter, so it lives in `?query=` and shows as a chip like any other.
 */
export function VersionFilter({
  releases,
}: {
  /** Oldest first; listed newest first. */
  releases: readonly AnalyticsRelease[]
}) {
  const t = useT()
  const { filterMap, addEqualFilter, onRemoveFilter } = useAnalyticsFilters()
  const selectedKey = [...filterMap.keys()].find(
    (key) => key.c === VERSION_ATTRIBUTE && key.o === 'equal',
  )
  const selected = selectedKey ? String(selectedKey.v) : ALL_VERSIONS
  const versions = releases.map((release) => release.value)
  // Newest first only when dated; otherwise keep the API's ranking.
  if (releases.some((release) => release.firstSeen)) versions.reverse()
  // A shared link can pick a version with no traffic in this range.
  if (selected && !versions.includes(selected)) versions.unshift(selected)

  return (
    <DropdownMenu>
      <DropdownMenuTrigger asChild>
        <Button
          variant="outline"
          size="sm"
          className={cn(
            'h-9 gap-1.5 text-[12px] font-medium',
            !selected && 'text-muted-foreground',
          )}
          aria-label={t('App version')}
        >
          <Tag className="h-3.5 w-3.5 shrink-0" />
          <span className="max-w-[140px] truncate">
            {selected || t('All versions')}
          </span>
          <ChevronDown className="h-3.5 w-3.5 shrink-0 opacity-50" />
        </Button>
      </DropdownMenuTrigger>
      <DropdownMenuContent
        align="start"
        className="max-h-[320px] w-[200px] overflow-y-auto"
      >
        <DropdownMenuLabel className="text-[11px] text-muted-foreground">
          {t('App version')}
        </DropdownMenuLabel>
        <DropdownMenuSeparator />
        <DropdownMenuRadioGroup
          value={selected}
          onValueChange={(value) => {
            if (value === selected) return
            if (value === ALL_VERSIONS) {
              if (selectedKey) onRemoveFilter(selectedKey)
            } else {
              addEqualFilter(VERSION_ATTRIBUTE, value)
            }
          }}
        >
          <DropdownMenuRadioItem value={ALL_VERSIONS} className="text-[12px]">
            {t('All versions')}
          </DropdownMenuRadioItem>
          {versions.map((version) => (
            <DropdownMenuRadioItem
              key={version}
              value={version}
              className="font-mono text-[12px]"
            >
              {version}
            </DropdownMenuRadioItem>
          ))}
        </DropdownMenuRadioGroup>
      </DropdownMenuContent>
    </DropdownMenu>
  )
}

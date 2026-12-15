import { useMemo, useState } from 'react'
import { useQuery } from '@tanstack/react-query'
import { Link } from '@tanstack/react-router'
import { ChevronDown, Gauge, List, Plus } from 'lucide-react'
import { Button } from '@/components/ui/button'
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuLabel,
  DropdownMenuSeparator,
  DropdownMenuTrigger,
} from '@/components/ui/dropdown-menu'
import { MenuItemContent } from '@/components/global/shared/ContextMenuIcon'
import {
  siteDomainsQueryOptions,
  useMonitors,
  useOrganizationScopes,
  useProject,
} from '@/lib/react-query/hooks'
import { canWriteMonitors } from '@/lib/console-access-checks'
import { useConsoleProfile } from '@/hooks/use-console-profile'
import { domainUrl } from '@/lib/domains/url'
import { proxyRuleServesActiveDeployment } from '@/lib/utils/proxy-domains'
import { openDialogAfterOverlayCloses } from '@/lib/utils/overlay-lock'
import type { ProbeType } from '@/lib/appwrite/monitors'
import { useT } from '@/lib/i18n/translate'
import { CreateMonitor } from '../CreateMonitor'
import type { ProbeForm } from '../ProbeFields'
import type { RuleForm } from '../RuleFields'
import { RESOURCE_PRESETS, type ResourcePreset } from '../presets'

type MonitorMenuProps = {
  projectId: string
  resourceType: 'function' | 'site'
  resourceId: string
  /** Names the new monitor after the resource. */
  resourceName: string
  /** A site's active deployment, whose domain the uptime check requests. */
  deploymentId?: string
}

/**
 * The Monitor menu on a function or site page: basic monitors for it, each
 * opening Create monitor filled in and scoped to the resource.
 */
export function MonitorMenu({
  projectId,
  resourceType,
  resourceId,
  resourceName,
  deploymentId,
}: MonitorMenuProps) {
  const t = useT()
  const { features } = useConsoleProfile()
  const { project } = useProject(projectId)
  const { access } = useOrganizationScopes(project?.teamId)
  const allowed = canWriteMonitors(access, features)
  const [menuOpen, setMenuOpen] = useState(false)
  const [createOpen, setCreateOpen] = useState(false)
  const [initial, setInitial] = useState<Partial<RuleForm>>()
  const [initialType, setInitialType] = useState<'usage' | ProbeType>('usage')
  const [initialProbe, setInitialProbe] = useState<Partial<ProbeForm>>()
  const { monitors } = useMonitors(allowed ? projectId : null)
  const watching = monitors.filter(
    (monitor) =>
      monitor.resourceType === resourceType &&
      monitor.resourceId === resourceId,
  ).length

  // A site's domains load when the menu opens, for the uptime check's URL.
  const { data: domains } = useQuery({
    ...siteDomainsQueryOptions(projectId, resourceId, 0, 100, ''),
    enabled: allowed && resourceType === 'site' && menuOpen,
  })
  const url = useMemo(() => {
    const served = (domains?.rules ?? [])
      .filter((rule) => proxyRuleServesActiveDeployment(rule, deploymentId))
      .sort((a, b) => a.domain.length - b.domain.length)
    return served[0] ? domainUrl(served[0].domain) : ''
  }, [domains, deploymentId])

  if (!allowed) return null

  const open = (preset: ResourcePreset | null) => {
    const name = preset ? `${t(preset.title)} · ${resourceName}` : ''
    if (preset?.uptime) {
      setInitialType('http')
      setInitialProbe({ name, url })
      setInitial(undefined)
    } else {
      setInitialType('usage')
      setInitialProbe(undefined)
      setInitial({
        name,
        resourceType,
        resourceId,
        // A blank monitor for the resource starts on its executions.
        metric: 'executions',
        ...preset?.form,
      })
    }
    openDialogAfterOverlayCloses(() => setCreateOpen(true))
  }

  return (
    <>
      <DropdownMenu open={menuOpen} onOpenChange={setMenuOpen}>
        <DropdownMenuTrigger asChild>
          <Button
            variant="outline"
            size="sm"
            className="h-8 gap-1.5 text-[13px]"
            aria-label={t('Monitor')}
          >
            <Gauge className="h-3.5 w-3.5" />
            <span className="hidden sm:inline">{t('Monitor')}</span>
            <ChevronDown className="h-3.5 w-3.5 text-muted-foreground" />
          </Button>
        </DropdownMenuTrigger>
        <DropdownMenuContent align="end" className="w-72">
          <DropdownMenuLabel className="text-[12px] font-normal text-muted-foreground">
            {resourceType === 'site'
              ? t('Create a monitor for this site')
              : t('Create a monitor for this function')}
          </DropdownMenuLabel>
          {RESOURCE_PRESETS[resourceType].map((preset) => (
            <DropdownMenuItem
              key={preset.id}
              disabled={preset.uptime && !url}
              onSelect={() => open(preset)}
            >
              <MenuItemContent icon={preset.icon}>
                <span className="flex flex-col">
                  <span>{t(preset.title)}</span>
                  <span className="text-[12px] text-muted-foreground">
                    {preset.uptime && !url
                      ? t('Add a domain to check its uptime.')
                      : t(preset.description)}
                  </span>
                </span>
              </MenuItemContent>
            </DropdownMenuItem>
          ))}
          <DropdownMenuItem onSelect={() => open(null)}>
            <MenuItemContent icon={Plus}>{t('Custom monitor')}</MenuItemContent>
          </DropdownMenuItem>
          <DropdownMenuSeparator />
          <DropdownMenuItem asChild>
            <Link to="/projects/$projectId/monitors" params={{ projectId }}>
              <MenuItemContent icon={List}>
                {t('View monitors')}
              </MenuItemContent>
              {/* How many monitors already watch this resource. */}
              {watching > 0 ? (
                <span className="ms-auto text-[12px] tabular-nums text-muted-foreground">
                  {watching}
                </span>
              ) : null}
            </Link>
          </DropdownMenuItem>
        </DropdownMenuContent>
      </DropdownMenu>
      <CreateMonitor
        open={createOpen}
        onOpenChange={setCreateOpen}
        projectId={projectId}
        initial={initial}
        initialType={initialType}
        initialProbe={initialProbe}
      />
    </>
  )
}

import { useEffect, useMemo, useRef, useState } from 'react'
import { useQuery } from '@tanstack/react-query'
import type { Flag, Models } from '@appwrite.io/console'
import {
  Check,
  Database,
  FolderPlus,
  Gauge,
  Globe,
  HardDrive,
  MessageSquare,
  Radio,
  Users,
  Zap,
  type LucideIcon,
} from 'lucide-react'
import { toast } from 'sonner'
import { Input } from '@/components/ui/input'
import { Label } from '@/components/ui/label'
import { useConsoleProfile } from '@/hooks/use-console-profile'
import {
  useVisitorCountryCode,
  useVisitorCountryResolutionComplete,
} from '@/hooks/use-visitor-country'
import { sdk } from '@/lib/appwrite/sdk'
import { canCreateProject } from '@/lib/console-access-checks'
import { useT } from '@/lib/i18n/translate'
import { ONBOARDING_EVENTS } from '@/lib/onboarding/analytics'
import { rankProjectRegions } from '@/lib/project-region-suggestion'
import {
  activeProjectsQueryOptions,
  PROJECT_NAME_MAX_LENGTH,
  useCreateProject,
  useOrganizationScopes,
  useRegions,
} from '@/lib/react-query/hooks'
import { useLocale } from '@/lib/react-query/hooks/locale'
import { getUserTimeZone } from '@/lib/timezones'
import { cn } from '@/lib/utils'
import { getErrorMessage } from '@/lib/utils/error-formatting'
import { VIDEOS_PRODUCT_ICON } from '@/lib/videos/product-icon'
import { ONBOARDING_PROJECTS_LIMIT } from '@/lib/onboarding/flow'
import {
  createSimulatedProjectId,
  updateOnboardingSimulation,
  ONBOARDING_SIMULATED_EXISTING_PROJECTS,
  type OnboardingSimulation,
} from '@/lib/onboarding/simulation'
import { ONBOARDING_MONO_LABEL_CLASS, OnboardingShell } from './OnboardingShell'
import type { OnboardingStepProps } from './types'

type ProjectChoice = { $id: string; name: string; region?: string }

/** Products a new project gets; Videos and Monitors show once they launch. */
const PRODUCTS: {
  id: string
  icon: LucideIcon
  label: string
  description: string
}[] = [
  {
    id: 'auth',
    icon: Users,
    label: 'Auth',
    description: 'Sessions, OAuth2, MFA, JWTs, and team roles',
  },
  {
    id: 'databases',
    icon: Database,
    label: 'Databases',
    description: 'Relational, document, vector, Postgres, and MySQL',
  },
  {
    id: 'realtime',
    icon: Radio,
    label: 'Realtime',
    description: 'WebSocket events for every change, plus presence',
  },
  {
    id: 'storage',
    icon: HardDrive,
    label: 'Storage',
    description: 'Resumable uploads and on-the-fly image transforms',
  },
  {
    id: 'videos',
    icon: VIDEOS_PRODUCT_ICON,
    label: 'Videos',
    description: 'Transcoding to adaptive HLS, DASH, and CMAF',
  },
  {
    id: 'functions',
    icon: Zap,
    label: 'Functions',
    description: 'Containers triggered by HTTP, cron, events, or email',
  },
  {
    id: 'messaging',
    icon: MessageSquare,
    label: 'Messaging',
    description: 'Email, SMS, and push with topics and scheduling',
  },
  {
    id: 'sites',
    icon: Globe,
    label: 'Sites',
    description: 'SSR and static apps from Git, with branch previews',
  },
  {
    id: 'monitors',
    icon: Gauge,
    label: 'Monitors',
    description: 'Threshold alerts on any project usage metric',
  },
]

function flagUrl(code: string | undefined): string | null {
  if (!code) return null
  return sdk.forConsole.avatars.getFlag({
    code: code.toLowerCase() as Flag,
    width: 80,
    height: 80,
    quality: 100,
  })
}

function FlagImage({ code, className }: { code?: string; className?: string }) {
  const src = flagUrl(code)
  if (!src) return <Globe className={cn('text-muted-foreground', className)} />
  return (
    <img
      src={src}
      alt=""
      className={cn(
        'rounded-lg border border-border/50 object-cover',
        className,
      )}
      onError={(event) => {
        ;(event.target as HTMLImageElement).style.visibility = 'hidden'
      }}
    />
  )
}

function ProductsIncluded() {
  const t = useT()
  const { features } = useConsoleProfile()
  // Gated like the project nav: Videos on its flag, Monitors on alerts.
  const products = PRODUCTS.filter((product) => {
    if (product.id === 'videos') return features.videos
    if (product.id === 'monitors') return features.alerts
    return true
  })
  return (
    <section className="space-y-3">
      <h2 className={cn('text-muted-foreground', ONBOARDING_MONO_LABEL_CLASS)}>
        {t('Included in every project')}
      </h2>
      {/*
        A single column on phones, then two and three. Descriptions wrap to
        two lines at most. Each cell draws its own end and bottom hairlines,
        and the frame clips the outer ones, so a short last row leaves blank
        space rather than a filled block.
      */}
      <div className="overflow-hidden rounded-xl border border-border">
        <div className="-me-px -mb-px grid grid-cols-1 sm:grid-cols-2 md:grid-cols-3">
          {products.map((product) => {
            const Icon = product.icon
            return (
              <div
                key={product.id}
                className="flex gap-3 border-e border-b border-border bg-background p-3.5"
              >
                <span className="flex h-7 w-7 shrink-0 items-center justify-center rounded-md bg-muted text-muted-foreground">
                  <Icon className="h-3.5 w-3.5" />
                </span>
                <div className="min-w-0">
                  <p className="truncate text-[13px] font-medium text-foreground">
                    {t(product.label)}
                  </p>
                  <p
                    className="line-clamp-2 text-[12px] leading-snug text-muted-foreground"
                    title={t(product.description)}
                  >
                    {t(product.description)}
                  </p>
                </div>
              </div>
            )
          })}
        </div>
      </div>
    </section>
  )
}

function RegionTiles({
  regions,
  value,
  suggested,
  onChange,
  disabled,
}: {
  regions: Models.ConsoleRegion[]
  value: string | null
  suggested: string | null
  onChange: (id: string) => void
  disabled: boolean
}) {
  const t = useT()
  return (
    <div
      role="radiogroup"
      aria-label={t('Region')}
      className="grid grid-cols-1 gap-2 sm:grid-cols-2 lg:grid-cols-3"
    >
      {regions.map((region) => {
        const selected = region.$id === value
        const comingSoon = region.disabled
        return (
          <button
            key={region.$id}
            type="button"
            role="radio"
            aria-checked={selected}
            disabled={disabled || comingSoon}
            onClick={() => onChange(region.$id)}
            className={cn(
              'flex cursor-pointer items-center gap-3 rounded-lg border px-3 py-2.5 text-start transition-colors outline-none focus-visible:ring-2 focus-visible:ring-ring/50 disabled:cursor-not-allowed',
              selected
                ? 'border-[color-mix(in_oklch,var(--brand-cta)_55%,transparent)] bg-[color-mix(in_oklch,var(--brand-cta)_6%,transparent)]'
                : 'border-border hover:bg-muted/40',
              comingSoon && 'opacity-50',
            )}
          >
            <FlagImage code={region.flag} className="h-8 w-8 shrink-0" />
            <span className="min-w-0 flex-1">
              <span className="block truncate text-[13px] font-medium text-foreground">
                {region.name || region.$id}
              </span>
              <span className="block font-mono text-[11px] text-muted-foreground">
                {comingSoon
                  ? t('Coming soon')
                  : region.$id === suggested
                    ? `${region.$id} · ${t('Closest to you')}`
                    : region.$id}
              </span>
            </span>
            {selected ? (
              <Check className="h-4 w-4 shrink-0 text-[var(--brand-cta)]" />
            ) : null}
          </button>
        )
      })}
    </div>
  )
}

function ProjectRows({
  projects,
  value,
  onChange,
}: {
  projects: ProjectChoice[]
  value: string
  onChange: (id: string) => void
}) {
  const t = useT()
  return (
    <div
      role="radiogroup"
      aria-label={t('Projects')}
      className="divide-y divide-border overflow-hidden rounded-xl border border-border"
    >
      {projects.map((project) => {
        const selected = project.$id === value
        return (
          <button
            key={project.$id}
            type="button"
            role="radio"
            aria-checked={selected}
            onClick={() => onChange(project.$id)}
            className={cn(
              'flex w-full cursor-pointer items-center gap-3 px-4 py-3 text-start transition-colors outline-none focus-visible:bg-muted/40',
              selected ? 'bg-muted/30' : 'hover:bg-muted/20',
            )}
          >
            <span className="min-w-0 flex-1">
              <span className="block truncate text-[14px] text-foreground">
                {project.name}
              </span>
              <span className="block truncate font-mono text-[11px] text-muted-foreground">
                {project.region
                  ? `${project.$id} · ${project.region}`
                  : project.$id}
              </span>
            </span>
            {selected ? (
              <Check className="h-4 w-4 shrink-0 text-[var(--brand-cta)]" />
            ) : null}
          </button>
        )
      })}
    </div>
  )
}

/**
 * Step 4: the project the rest of the flow connects to. Onboarding creates
 * at most one project: an organization without projects creates its first
 * here (name and region, closest region preselected), and one that already
 * has projects picks one of them. A second project would bring plan limits
 * and pricing into the flow.
 */
export function ProjectStep({
  frame,
  prefs,
  goNext,
  track,
  orgId,
  simulation,
}: OnboardingStepProps & {
  orgId: string | null
  simulation: OnboardingSimulation | null
}) {
  const t = useT()
  const { features } = useConsoleProfile()
  const simulated = simulation !== null
  const supportsMultiRegion = features.multiRegion

  const projectsQuery = useQuery({
    ...activeProjectsQueryOptions(orgId, 0, ONBOARDING_PROJECTS_LIMIT),
    enabled: !!orgId && !simulated,
  })
  const { access } = useOrganizationScopes(simulated ? null : orgId)
  const createProject = useCreateProject(orgId)

  const projects: ProjectChoice[] = useMemo(() => {
    if (simulation) {
      return [
        ...simulation.createdProjects,
        ...(simulation.scenario.hasProjects
          ? ONBOARDING_SIMULATED_EXISTING_PROJECTS
          : []),
      ]
    }
    return (projectsQuery.data?.projects ?? []).map((project) => ({
      $id: project.$id,
      name: project.name,
      region: project.region,
    }))
  }, [simulation, projectsQuery.data?.projects])

  const canCreate = simulated || canCreateProject(access, features)
  const hasProjects = projects.length > 0

  const [choice, setChoice] = useState<string | null>(prefs.projectId)
  // Default to the latest project once the list arrives.
  const choiceTouchedRef = useRef(false)
  useEffect(() => {
    if (choiceTouchedRef.current) return
    if (prefs.projectId && projects.some((p) => p.$id === prefs.projectId)) {
      setChoice(prefs.projectId)
      return
    }
    setChoice(hasProjects ? projects[0]!.$id : null)
  }, [hasProjects, prefs.projectId, projects])

  const listLoading = !simulated && !!orgId && projectsQuery.isLoading
  // Create only the organization's first project.
  const creating = !listLoading && !hasProjects
  const [name, setName] = useState(() => t('My first project'))
  const [nameError, setNameError] = useState<string | null>(null)
  const [region, setRegion] = useState<string | null>(null)
  const [pending, setPending] = useState(false)

  const { regions, isLoading: regionsLoading } = useRegions(
    supportsMultiRegion && creating,
  )
  const typedRegions = regions as Models.ConsoleRegion[]
  const availableRegionIds = useMemo(
    () => typedRegions.filter((r) => !r.disabled).map((r) => r.$id),
    [typedRegions],
  )
  const visitorCountryCode = useVisitorCountryCode()
  const visitorCountryReady = useVisitorCountryResolutionComplete()
  const { data: locale } = useLocale()

  // Rank only once the visitor's country is known, so the tiles never reshuffle.
  const locationReady = !!visitorCountryCode || visitorCountryReady
  const rankedRegionIds = useMemo(() => {
    if (!locationReady || availableRegionIds.length === 0) return []
    return rankProjectRegions({
      countryCode: visitorCountryCode,
      continentCode: locale?.continentCode,
      timeZone: getUserTimeZone(),
      availableRegionIds,
    })
  }, [
    availableRegionIds,
    locale?.continentCode,
    locationReady,
    visitorCountryCode,
  ])
  const suggestedRegion = rankedRegionIds[0] ?? null

  // Closest first; regions that are not open yet stay at the end.
  const orderedRegions = useMemo(() => {
    const rank = (id: string) => {
      const index = rankedRegionIds.indexOf(id.toLowerCase())
      return index === -1 ? Number.MAX_SAFE_INTEGER : index
    }
    return [...typedRegions].sort((a, b) => rank(a.$id) - rank(b.$id))
  }, [rankedRegionIds, typedRegions])

  useEffect(() => {
    if (region || !suggestedRegion) return
    setRegion(suggestedRegion)
  }, [region, suggestedRegion])

  const noAccess = !canCreate && !hasProjects && !listLoading

  const handleContinue = async () => {
    if (noAccess) {
      goNext({ projectId: null })
      return
    }
    if (!creating) {
      if (!choice) return
      track(ONBOARDING_EVENTS.projectSelected)
      goNext({ projectId: choice })
      return
    }

    const trimmed = name.trim()
    if (!trimmed) {
      setNameError(t('Name is required'))
      return
    }
    if (supportsMultiRegion && !region) {
      toast.error(t('Please select a region'))
      return
    }

    setPending(true)
    try {
      let projectId: string
      if (simulation) {
        projectId = createSimulatedProjectId()
        const created = {
          $id: projectId,
          name: trimmed,
          region: region ?? 'fra',
        }
        updateOnboardingSimulation((current) => ({
          ...current,
          createdProjects: [created, ...current.createdProjects],
        }))
      } else {
        const project = await createProject.mutateAsync({
          name: trimmed,
          region: supportsMultiRegion ? (region ?? undefined) : undefined,
        })
        projectId = project.$id
      }
      track(ONBOARDING_EVENTS.projectCreated, {
        region: region ?? undefined,
      })
      // The next step names the project; a toast would cover its footer.
      goNext({ projectId })
    } catch (error) {
      track(ONBOARDING_EVENTS.projectCreationFailed)
      toast.error(getErrorMessage(error, t('Failed to create project')))
    } finally {
      setPending(false)
    }
  }

  const title = hasProjects
    ? t('Choose a project')
    : t('Create your first project')
  const description = hasProjects
    ? t('Pick the project to connect.')
    : t(
        'A project is the backend for one app: its users, data, files, and code, hosted in the region you choose.',
      )

  return (
    <OnboardingShell
      step="project"
      title={title}
      description={description}
      onBack={frame.onBack}
      notice={frame.notice}
      busy={pending}
      primary={{
        label: creating && !noAccess ? t('Create project') : t('Continue'),
        onClick: () => void handleContinue(),
        disabled:
          listLoading ||
          (creating && supportsMultiRegion && !region) ||
          (hasProjects && !choice),
      }}
    >
      <div className="space-y-8">
        {noAccess ? (
          <div className="flex gap-3 rounded-xl border border-border bg-muted/30 p-4">
            <FolderPlus className="mt-0.5 h-4 w-4 shrink-0 text-muted-foreground" />
            <p className="text-[13px] leading-relaxed text-muted-foreground">
              {t(
                'Your role cannot create projects in this organization. Continue, then ask an owner to create one or to change your role.',
              )}
            </p>
          </div>
        ) : null}

        {hasProjects ? (
          <ProjectRows
            projects={projects}
            value={choice ?? ''}
            onChange={(id) => {
              choiceTouchedRef.current = true
              setChoice(id)
            }}
          />
        ) : null}

        {creating && canCreate ? (
          <div className="space-y-6">
            <div className="space-y-2">
              <Label htmlFor="onboarding-project-name">
                {t('Project name')}
              </Label>
              <Input
                id="onboarding-project-name"
                value={name}
                maxLength={PROJECT_NAME_MAX_LENGTH}
                disabled={pending}
                onChange={(event) => {
                  setName(event.target.value)
                  if (nameError) setNameError(null)
                }}
                onKeyDown={(event) => {
                  if (event.key === 'Enter') {
                    event.preventDefault()
                    void handleContinue()
                  }
                }}
                className={cn(
                  'h-10 text-[14px]',
                  nameError && 'border-destructive',
                )}
              />
              {nameError ? (
                <p className="text-[12px] text-destructive">{nameError}</p>
              ) : null}
            </div>

            {supportsMultiRegion ? (
              <div className="space-y-2">
                <Label>{t('Region')}</Label>
                {regionsLoading || !locationReady ? (
                  <div className="grid grid-cols-1 gap-2 sm:grid-cols-2 lg:grid-cols-3">
                    {Array.from({ length: 6 }, (_, index) => (
                      <div
                        key={index}
                        className="h-[58px] animate-pulse rounded-lg border border-border bg-muted/40"
                      />
                    ))}
                  </div>
                ) : (
                  <RegionTiles
                    regions={orderedRegions}
                    value={region}
                    suggested={suggestedRegion}
                    onChange={setRegion}
                    disabled={pending}
                  />
                )}
                <p className="text-[12px] text-muted-foreground">
                  {t(
                    'Pick the region closest to your users. You cannot move a project later.',
                  )}
                </p>
              </div>
            ) : null}
          </div>
        ) : null}

        <ProductsIncluded />
      </div>
    </OnboardingShell>
  )
}

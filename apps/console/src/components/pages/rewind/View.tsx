import { useCallback, useEffect, useMemo, useState } from 'react'
import { useQuery, useQueryClient } from '@tanstack/react-query'
import { Link, useNavigate } from '@tanstack/react-router'
import { Loader2 } from 'lucide-react'
import { useAuth } from '@/components/global/auth/RequireAuth'
import { ConsoleLayout } from '@/components/global/layout/ConsoleLayout'
import { useDebugMode } from '@/components/global/providers/DebugMode'
import { CommandCenter } from '@/components/global/shared/CommandCenter'
import { Button } from '@/components/ui/button'
import { useAnalytics } from '@/hooks/use-analytics'
import { useKeyboardShortcut } from '@/hooks/use-keyboard-shortcuts'
import { useT } from '@/lib/i18n/translate'
import { OPEN_COMMAND_CENTER_SHORTCUT_OPTIONS } from '@/lib/keyboard-shortcuts/use-global-command-shortcuts'
import {
  organizationsQueryOptions,
  useCreateProject,
} from '@/lib/react-query/hooks'
import { rememberRewindVisit, type RewindTrack } from '@/lib/rewind/analytics'
import {
  rewindDataQueryOptions,
  rewindShipsQueryOptions,
} from '@/lib/rewind/account-data'
import { isOnlyPlanned, savePlan } from '@/lib/rewind/plan'
import { rigToday, rigToRewindData, useRewindRig } from '@/lib/rewind/rig'
import type {
  RewindChoices,
  RewindData,
  RewindGoalId,
  RewindProject,
  RewindShips,
  RewindSlideId,
} from '@/lib/rewind/types'
import { RewindRigPanel } from './_components/RewindRigPanel'
import { RewindStage } from './_components/RewindStage'
import type { RewindNewProject } from './_components/RewindStart'

const GOAL_PAGES = {
  launch: '/projects/$projectId/sites/create',
  users: '/projects/$projectId/auth/users',
  auth: '/projects/$projectId/auth/settings',
  agent: '/projects/$projectId/agents',
} as const satisfies Record<RewindGoalId, string>

const NO_SHIPS: RewindShips = { days: [], isRecent: false, isShared: false }

/** A project from a moment ago, with nothing in it yet. */
const newProject = (
  id: string,
  name: string,
  createdAt: Date,
  region: string | null,
): RewindProject => ({
  id,
  name,
  createdAt,
  isFirst: true,
  isOwn: true,
  isShared: false,
  isNew: true,
  region: region === 'default' ? null : region,
  milestones: [{ kind: 'created', at: createdAt }],
  products: [],
  split: [],
  hasDomain: false,
  hasGit: false,
  days: [],
  countries: [],
  users: 0,
  userMarks: [],
})

export function View() {
  const t = useT()
  const navigate = useNavigate()
  const queryClient = useQueryClient()
  const { account, isFetched } = useAuth()
  const { track } = useAnalytics()
  const { isDebugModeOpen } = useDebugMode()
  const [commandCenterOpen, setCommandCenterOpen] = useState(false)
  const [slide, setSlide] = useState<RewindSlideId>('opening')
  const openCommandCenter = useCallback(() => setCommandCenterOpen(true), [])
  useKeyboardShortcut(
    'meta+k',
    openCommandCenter,
    OPEN_COMMAND_CENTER_SHORTCUT_OPTIONS,
  )
  useKeyboardShortcut(
    'control+k',
    openCommandCenter,
    OPEN_COMMAND_CENTER_SHORTCUT_OPTIONS,
  )

  const isGuest = isFetched && !account
  useEffect(() => {
    if (isGuest) rememberRewindVisit('rewind')
  }, [isGuest])

  const rig = useRewindRig()
  const isRigged = rig.enabled
  const report = useCallback<RewindTrack>(
    (event, props) => {
      // Test data is staff looking around, not someone's year.
      if (!isRigged) track(event, props)
    },
    [isRigged, track],
  )
  /** Test data never touches a real account, so its projects only live here. */
  const [rigProject, setRigProject] = useState<RewindProject | null>(null)
  useEffect(() => setRigProject(null), [rig.values, rig.enabled])
  const rigData = useMemo(() => {
    const values = rigToRewindData(rig.values)
    return rigProject ? { ...values, project: rigProject } : values
  }, [rig.values, rigProject])
  const query = useQuery({
    ...rewindDataQueryOptions(queryClient, account ?? null),
    enabled: Boolean(account) && !rig.enabled,
  })
  const { data: ships = NO_SHIPS, isLoading: isLoadingShips } = useQuery({
    ...rewindShipsQueryOptions(queryClient, account ?? null),
    enabled: Boolean(account) && !rig.enabled,
  })
  /** A project made here stays a plan after a reload, until it is used. */
  const ownData = useMemo<RewindData | null>(() => {
    if (!query.data) return null
    const own = { ...query.data, ships }
    return own.project && !own.project.isNew && isOnlyPlanned(own.project)
      ? { ...own, project: { ...own.project, isNew: true } }
      : own
  }, [query.data, ships])
  const data = rig.enabled ? rigData : ownData

  const { data: organizations } = useQuery({
    ...organizationsQueryOptions(),
    enabled: Boolean(account) && !rig.enabled,
  })
  const teams = organizations?.teams ?? []
  const preferred = account?.prefs?.organization as string | undefined
  const orgId =
    teams.find((team) => team.$id === preferred)?.$id ?? teams[0]?.$id
  const { mutateAsync } = useCreateProject(orgId)
  const createProject = async (
    { name, region }: RewindNewProject,
    { app, framework }: RewindChoices,
  ) => {
    if (rig.enabled) {
      await new Promise((resolve) => window.setTimeout(resolve, 600))
      setRigProject(newProject('rig-new', name, rigToday(), region ?? null))
      return
    }
    const project = await mutateAsync({ name, region })
    savePlan({ projectId: project.$id, app, framework })
    queryClient.setQueryData(
      rewindDataQueryOptions(queryClient, account ?? null).queryKey,
      (current) =>
        current && {
          ...current,
          project: newProject(
            project.$id,
            project.name,
            new Date(project.$createdAt),
            project.region ?? null,
          ),
        },
    )
  }

  const projectId = data?.project?.id
  const openProject = useCallback(() => {
    if (!projectId || rig.enabled) return
    void navigate({ to: '/projects/$projectId', params: { projectId } })
  }, [navigate, projectId, rig.enabled])
  const openGoal = useCallback(
    (goal: RewindGoalId) => {
      // Rigged projects do not exist, so there is nothing to open.
      if (!projectId || rig.enabled) return
      void navigate({ to: GOAL_PAGES[goal], params: { projectId } })
    },
    [navigate, projectId, rig.enabled],
  )

  let intro = (
    <Loader2
      className="size-5 animate-spin text-[#a8a8b3]"
      aria-label={t('Loading')}
    />
  )
  if (!account) {
    intro = (
      <>
        <h1 className="font-aeonik-pro text-[36px] font-medium leading-[1.05] tracking-[-0.025em] md:text-[60px]">
          {t('See your 2026 on Appwrite.')}
        </h1>
        <p className="mt-4 text-[15px] leading-[22px] text-[#a8a8b3] md:text-[17px] md:leading-[27px]">
          {t('Sign in to your Appwrite account to see your year in review.')}
        </p>
        <Button
          asChild
          className="mt-6 bg-[#fd366e] text-white hover:bg-[#fd366e]/90"
        >
          <Link to="/sign-in" search={{ redirect: '/rewind' }}>
            {t('Sign in')}
          </Link>
        </Button>
      </>
    )
  } else if (query.isError) {
    intro = (
      <>
        <h1 className="font-aeonik-pro text-[28px] font-medium leading-[1.1] tracking-[-0.02em] md:text-[40px]">
          {t('Something went wrong. Please try again.')}
        </h1>
        <Button
          type="button"
          variant="outline"
          className="mt-6"
          onClick={() => void query.refetch()}
        >
          {t('Try again')}
        </Button>
      </>
    )
  }

  return (
    <>
      <ConsoleLayout
        header={{ onCommandCenterOpen: openCommandCenter }}
        showFooter={false}
        fixedLayout
      >
        <div className="relative flex min-h-0 flex-1">
          <RewindStage
            key={account?.$id ?? 'guest'}
            data={data}
            isLoading={isLoadingShips}
            canAutoplay={!rig.enabled || rig.autoplay}
            intro={intro}
            onCreateProject={createProject}
            onOpenProject={openProject}
            onOpenGoal={openGoal}
            onSlideChange={setSlide}
            onTrack={report}
          />
          {isDebugModeOpen ? <RewindRigPanel slide={slide} /> : null}
        </div>
      </ConsoleLayout>
      <CommandCenter
        open={commandCenterOpen}
        onOpenChange={setCommandCenterOpen}
        context="account"
      />
    </>
  )
}

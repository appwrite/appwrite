import { useEffect, useRef, useState } from 'react'
import { Link, useNavigate, useRouter } from '@tanstack/react-router'
import {
  PauseCircle,
  ArrowUpCircle,
  RotateCcw,
  Check,
  Loader2,
} from 'lucide-react'
import { Button } from '@/components/ui/button'
import { Progress } from '@/components/ui/progress'
import { FullScreenCurtain } from '@/components/global/shared/FullScreenCurtain'
import { useT } from '@/lib/i18n/translate'
import { useResumeProject } from '@/lib/react-query/hooks'
import { cn } from '@/lib/utils'
import { toast } from 'sonner'
import { analyticsAttrs } from '@/lib/analytics-actions'

type PausedProjectCurtainProps = {
  projectId: string
  teamId: string
  /** Keeps the curtain mounted while the restore runs, after the cached project turns active. */
  onRestoringChange?: (restoring: boolean) => void
  onRestoreSuccess?: () => void
}

type RestorePhase = 'idle' | 'restoring' | 'restored'

/** What the restore does, in order; each step takes the time beside it. */
const RESTORE_STEPS = [
  { label: 'Verifying access', duration: 900 },
  { label: 'Lifting the pause', duration: 1500 },
  { label: 'Reopening API access', duration: 1400 },
  { label: 'Loading project data', duration: 1200 },
] as const

/** The bar waits here, creeping toward the cap, until the API confirms the restore. */
const HOLD_PERCENT = 90
const HOLD_CAP_PERCENT = 96
/** How long the bar takes to fill once the restore is confirmed late. */
const FINISH_MS = 500
/** How long "Project restored" stays up before the project opens. */
const RESTORED_MS = 900

function easeInOut(fraction: number): number {
  return fraction < 0.5
    ? 2 * fraction * fraction
    : 1 - Math.pow(-2 * fraction + 2, 2) / 2
}

/** Scripted progress at `elapsed` ms: each step eases through its share of the bar. */
function scriptedPercent(elapsed: number): number {
  const share = 100 / RESTORE_STEPS.length
  let start = 0
  for (const [index, step] of RESTORE_STEPS.entries()) {
    if (elapsed < start + step.duration) {
      return (index + easeInOut((elapsed - start) / step.duration)) * share
    }
    start += step.duration
  }
  return 100
}

function RestoringIcon() {
  return <Loader2 className="size-7 animate-spin text-foreground" aria-hidden />
}

function RestoredIcon() {
  return (
    <Check
      className="size-8 text-green-600 dark:text-green-500"
      strokeWidth={2.5}
      aria-hidden
    />
  )
}

/**
 * Full-screen curtain shown when a project is paused.
 * Blocks access to all project-scoped pages. Encourages upgrade to avoid pausing,
 * with a secondary "Restore project" action that resumes the project behind a
 * stepped progress bar, so bringing it back reads as a deliberate operation.
 */
export function PausedProjectCurtain({
  projectId,
  teamId,
  onRestoringChange,
  onRestoreSuccess,
}: PausedProjectCurtainProps) {
  const t = useT()
  const navigate = useNavigate()
  const router = useRouter()
  const resumeMutation = useResumeProject(projectId)
  const [phase, setPhase] = useState<RestorePhase>('idle')
  const [percent, setPercent] = useState(0)
  const confirmedRef = useRef(false)

  // Drive the bar while restoring. It never passes HOLD_PERCENT before the API
  // confirms, so a slow restore waits on the last step instead of finishing early.
  useEffect(() => {
    if (phase !== 'restoring') return
    const startedAt = performance.now()
    let heldAt: number | null = null
    let finish: { from: number; at: number } | null = null
    let shown = 0
    let frame = 0

    const tick = (now: number) => {
      let next = scriptedPercent(now - startedAt)
      if (!confirmedRef.current && next > HOLD_PERCENT) {
        heldAt ??= now
        next =
          HOLD_PERCENT +
          (HOLD_CAP_PERCENT - HOLD_PERCENT) *
            (1 - Math.exp(-(now - heldAt) / 3000))
      } else if (confirmedRef.current && heldAt !== null) {
        finish ??= { from: shown, at: now }
        const fraction = Math.min(1, (now - finish.at) / FINISH_MS)
        next = finish.from + (100 - finish.from) * easeInOut(fraction)
      }
      shown = next
      setPercent(next)
      if (next >= 100) {
        setPhase('restored')
        return
      }
      frame = requestAnimationFrame(tick)
    }

    frame = requestAnimationFrame(tick)
    return () => cancelAnimationFrame(frame)
  }, [phase])

  // The parent passes inline callbacks; keep the latest so its re-renders do not
  // restart the "Project restored" hold below.
  const openProjectRef = useRef(() => {})
  useEffect(() => {
    openProjectRef.current = () => {
      onRestoreSuccess?.()
      onRestoringChange?.(false)
      toast.success(t('Project resumed successfully'))
      // Mutation invalidates project and all project-scoped queries. Navigate to overview
      // so the layout and overview load with fresh data and avoid HTTP errors.
      navigate({
        to: '/projects/$projectId',
        params: { projectId },
      })
    }
  })

  // Hold "Project restored" briefly, then open the project.
  useEffect(() => {
    if (phase !== 'restored') return
    const timer = window.setTimeout(() => openProjectRef.current(), RESTORED_MS)
    return () => window.clearTimeout(timer)
  }, [phase])

  async function handleRestore() {
    confirmedRef.current = false
    setPercent(0)
    setPhase('restoring')
    onRestoringChange?.(true)
    try {
      await resumeMutation.mutateAsync()
      await router.invalidate()
      confirmedRef.current = true
    } catch (e) {
      setPhase('idle')
      onRestoringChange?.(false)
      const message =
        e && typeof e === 'object' && 'message' in e
          ? String((e as { message: string }).message)
          : t('Failed to resume project. Please try again.')
      toast.error(message)
    }
  }

  if (phase !== 'idle') {
    const restored = phase === 'restored'
    const current = restored
      ? RESTORE_STEPS.length
      : Math.min(
          RESTORE_STEPS.length - 1,
          Math.floor(percent / (100 / RESTORE_STEPS.length)),
        )

    return (
      <FullScreenCurtain
        icon={restored ? RestoredIcon : RestoringIcon}
        title={restored ? t('Project restored') : t('Restoring project')}
        description={
          restored
            ? t('Opening your project.')
            : t(
                'This usually takes a few seconds. Please keep this window open.',
              )
        }
      >
        <div className="mt-8 w-[calc(100vw-2rem)] max-w-md rounded-lg border border-border bg-background p-5 text-left">
          <ol className="space-y-3" aria-live="polite">
            {RESTORE_STEPS.map((step, index) => {
              const done = index < current
              const active = index === current
              return (
                <li
                  key={step.label}
                  className="flex items-center gap-2.5 text-[13px] leading-normal"
                >
                  <span className="flex size-4 shrink-0 items-center justify-center">
                    {done ? (
                      <Check
                        className="size-4 text-green-600 dark:text-green-500"
                        strokeWidth={2.5}
                      />
                    ) : active ? (
                      <Loader2 className="size-4 animate-spin text-foreground" />
                    ) : (
                      <span className="size-1.5 rounded-full bg-muted-foreground/40" />
                    )}
                  </span>
                  <span
                    className={cn(
                      done || active
                        ? 'text-foreground'
                        : 'text-muted-foreground',
                    )}
                  >
                    {t(step.label)}
                  </span>
                </li>
              )
            })}
          </ol>
          <div className="mt-5 border-t border-border pt-4">
            <Progress
              value={percent}
              aria-label={t('Restoring project')}
              className="h-1.5"
            />
            <div className="mt-2 flex items-center justify-between text-[12px] tabular-nums text-muted-foreground">
              <span>
                {t('Step {current} of {total}')
                  .replace(
                    '{current}',
                    String(Math.min(current + 1, RESTORE_STEPS.length)),
                  )
                  .replace('{total}', String(RESTORE_STEPS.length))}
              </span>
              <span>{Math.floor(percent)}%</span>
            </div>
          </div>
        </div>
      </FullScreenCurtain>
    )
  }

  return (
    <FullScreenCurtain
      icon={PauseCircle}
      title={t('Project paused')}
      description={t(
        'This project has been paused due to inactivity. Your data is safe and will remain intact.',
      )}
      actions={
        <>
          <Button asChild variant="brandCta" className="gap-1.5">
            <Link
              to="/upgrade"
              search={{ orgId: teamId }}
              {...analyticsAttrs('paused-project-upgrade')}
            >
              <ArrowUpCircle className="size-4" />
              {t('Upgrade plan')}
            </Link>
          </Button>
          <Button
            variant="outline"
            disabled={resumeMutation.isPending}
            onClick={handleRestore}
            className="gap-1.5"
          >
            <RotateCcw className="size-4" />
            {t('Restore project')}
          </Button>
        </>
      }
      footer={
        <Button
          variant="ghost"
          className="mt-6 text-muted-foreground"
          onClick={() =>
            navigate({
              to: '/organizations/$orgId',
              params: { orgId: teamId },
            })
          }
        >
          {t('Back to organization')}
        </Button>
      }
    >
      <p className="mt-2 text-[14px] text-muted-foreground">
        {t(
          'Upgrade your plan to avoid pausing, or restore the project to continue using it now.',
        )}
      </p>

      {resumeMutation.error && (
        <p className="mt-4 text-[13px] text-destructive">
          {resumeMutation.error instanceof Error
            ? resumeMutation.error.message
            : t('Failed to resume project.')}
        </p>
      )}
    </FullScreenCurtain>
  )
}

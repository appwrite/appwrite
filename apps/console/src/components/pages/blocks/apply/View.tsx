import { useEffect, useMemo, useState } from 'react'
import { Link, useNavigate } from '@tanstack/react-router'
import { useQueries } from '@tanstack/react-query'
import { toast } from 'sonner'
import {
  AlertCircle,
  Building2,
  CheckCircle2,
  FolderX,
  Loader2,
  ShieldAlert,
  UserX,
} from 'lucide-react'
import { BlockResourceType, type Models } from '@appwrite.io/console'
import { useAuth } from '@/components/global/auth/RequireAuth'
import { ConsoleLayout } from '@/components/global/layout/ConsoleLayout'
import { EmptyState } from '@/components/global/shared/EmptyState'
import { Badge } from '@/components/ui/badge'
import { Button } from '@/components/ui/button'
import { Checkbox } from '@/components/ui/checkbox'
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogHeader,
  DialogTitle,
} from '@/components/ui/dialog'
import { Label } from '@/components/ui/label'
import { Textarea } from '@/components/ui/textarea'
import { isOperatorAccount, type OperatorAccount } from '@/lib/operator-account'
import {
  blocksQueryOptions,
  useCreateBlocks,
  useUpdateOrganizationStatus,
  useUpdateUserStatus,
} from '@/lib/react-query/hooks/manager'
import { formatProjectNameForDisplay } from '@/lib/react-query/hooks/projects'
import { cn } from '@/lib/utils'
import {
  BLOCK_APPLY_REASON_MAX,
  buildBlockApplyPlan,
  isInactivityPause,
  stepKey,
  type BlockApplySearch,
  type BlockApplyStep,
} from './plan'

type StepState =
  | { status: 'idle' }
  | { status: 'running' }
  | { status: 'done' }
  | { status: 'failed'; message: string }

const KIND_META = {
  project: { label: 'Block project', icon: FolderX },
  organization: { label: 'Block organization', icon: Building2 },
  user: { label: 'Block account', icon: UserX },
} as const

const KIND_HINT = {
  project: 'Stops the project serving requests, sites and functions.',
  organization: 'Makes the organization read-only. Its sites answer 402.',
  user: 'Blocks the console account and signs it out everywhere.',
} as const

function errorMessage(error: unknown): string {
  if (error instanceof Error && error.message) return error.message
  return String(error)
}

/**
 * `/blocks/apply`: one confirm for every block an abuse report recommends.
 * The link lists the targets; the operator reviews, unticks what to skip,
 * and applies. Steps run in order: projects, organization, accounts.
 */
export function BlocksApplyView({ search }: { search: BlockApplySearch }) {
  const { account: rawAccount } = useAuth()
  const account = rawAccount as OperatorAccount | undefined
  const navigate = useNavigate()

  useEffect(() => {
    if (!account) return
    if (!isOperatorAccount(account)) {
      navigate({ to: '/account', replace: true })
    }
  }, [account, navigate])

  const steps = useMemo(() => buildBlockApplyPlan(search), [search])
  const projectSteps = steps.filter((s) => s.kind === 'project')

  // Existing blocks per project, so an already blocked project starts unticked.
  const projectBlocks = useQueries({
    queries: projectSteps.map((s) => blocksQueryOptions(s.id)),
  })
  const projectInfo = new Map<
    string,
    { loading: boolean; blocked: boolean; paused: boolean; meta?: Models.ManagerBlock }
  >()
  projectSteps.forEach((s, i) => {
    const q = projectBlocks[i]
    const blocks = q?.data?.blocks ?? []
    const projectLevel = blocks.filter(
      (b) => b.resourceType === BlockResourceType.Projects,
    )
    projectInfo.set(s.id, {
      loading: !!q?.isLoading,
      blocked: projectLevel.some((b) => !isInactivityPause(b.reason)),
      paused: projectLevel.some((b) => isInactivityPause(b.reason)),
      meta: blocks[0],
    })
  })

  const [reason, setReason] = useState(
    (search.reason ?? '').slice(0, BLOCK_APPLY_REASON_MAX),
  )
  const [skipped, setSkipped] = useState<Set<string>>(new Set())
  const [states, setStates] = useState<Record<string, StepState>>({})
  const [confirmOpen, setConfirmOpen] = useState(false)
  const [running, setRunning] = useState(false)

  // Untick projects that are already blocked, once their lookup lands.
  const alreadyBlockedKey = projectSteps
    .filter((s) => projectInfo.get(s.id)?.blocked)
    .map(stepKey)
    .join('|')
  useEffect(() => {
    if (!alreadyBlockedKey) return
    setSkipped((prev) => {
      const next = new Set(prev)
      for (const key of alreadyBlockedKey.split('|')) next.add(key)
      return next
    })
  }, [alreadyBlockedKey])

  const createBlocks = useCreateBlocks()
  const updateOrganization = useUpdateOrganizationStatus()
  const updateUser = useUpdateUserStatus()

  const selected = steps.filter((s) => !skipped.has(stepKey(s)))
  const finished = steps.length > 0 && steps.every((s) => {
    const st = states[stepKey(s)]?.status
    return skipped.has(stepKey(s)) || st === 'done'
  })

  const setState = (step: BlockApplyStep, state: StepState) =>
    setStates((prev) => ({ ...prev, [stepKey(step)]: state }))

  const toggle = (step: BlockApplyStep, checked: boolean) => {
    setSkipped((prev) => {
      const next = new Set(prev)
      if (checked) next.delete(stepKey(step))
      else next.add(stepKey(step))
      return next
    })
  }

  const runStep = async (step: BlockApplyStep) => {
    const trimmed = reason.trim() || undefined
    if (step.kind === 'project') {
      const result = await createBlocks.mutateAsync({
        projectIds: [step.id],
        resourceType: BlockResourceType.Projects,
        resourceIds: [],
        reason: trimmed,
      })
      if (result.failed.length > 0) {
        throw new Error(result.failed[0]?.message ?? 'Block failed')
      }
      return
    }
    if (step.kind === 'organization') {
      await updateOrganization.mutateAsync({
        teamId: step.id,
        status: false,
        reason: trimmed,
      })
      return
    }
    const isEmail = step.id.includes('@')
    await updateUser.mutateAsync({
      status: false,
      ...(isEmail ? { email: step.id } : { userId: step.id }),
      reason: trimmed,
    })
  }

  const handleApply = async () => {
    setConfirmOpen(false)
    setRunning(true)
    let failed = 0
    let done = 0
    for (const step of selected) {
      if (states[stepKey(step)]?.status === 'done') continue
      setState(step, { status: 'running' })
      try {
        await runStep(step)
        setState(step, { status: 'done' })
        done += 1
      } catch (error) {
        setState(step, { status: 'failed', message: errorMessage(error) })
        failed += 1
      }
    }
    setRunning(false)
    if (failed === 0) {
      toast.success(done === 1 ? '1 block applied' : `${done} blocks applied`)
    } else {
      toast.warning(`Applied ${done} of ${done + failed} blocks`, {
        description: 'Failed steps are marked below. Apply again to retry them.',
      })
    }
  }

  const pending = selected.filter(
    (s) => states[stepKey(s)]?.status !== 'done',
  )

  return (
    <ConsoleLayout showFooter>
      <div className="mx-auto flex w-full max-w-3xl items-center justify-between gap-3 px-4 py-4 sm:px-6">
        <div className="flex flex-col gap-1">
          <h1 className="text-[20px] font-semibold text-foreground">
            Apply blocks
          </h1>
          <p className="text-[13px] text-muted-foreground">
            Review the blocks this link recommends, then apply them in one go.
          </p>
        </div>
        <Button asChild variant="outline" size="sm" className="h-9 text-[13px]">
          <Link to="/blocks">All blocks</Link>
        </Button>
      </div>

      <div className="border-b border-border" />

      <div className="mx-auto w-full max-w-3xl space-y-6 px-4 py-6 sm:px-6">
        {steps.length === 0 ? (
          <EmptyState
            icon={ShieldAlert}
            title="Nothing to block"
            description="This link names no project, organization or account. Add projects, org or users to the URL."
          />
        ) : (
          <section className="overflow-hidden rounded-xl border border-border bg-card/50">
            <div className="flex items-center justify-between gap-2 px-6 py-4">
              <div>
                <h3 className="text-[15px] font-semibold text-foreground">
                  Steps
                </h3>
                <p className="mt-1 text-[13px] text-muted-foreground">
                  Untick anything you don't want to block.
                </p>
              </div>
              {search.ref && (
                <Badge variant="secondary" className="font-mono text-[11px] font-normal">
                  {search.ref}
                </Badge>
              )}
            </div>
            <div className="border-t border-border" />

            <ul className="divide-y divide-border">
              {steps.map((step) => {
                const key = stepKey(step)
                const meta = KIND_META[step.kind]
                const Icon = meta.icon
                const state = states[key] ?? { status: 'idle' }
                const info =
                  step.kind === 'project' ? projectInfo.get(step.id) : undefined
                const checked = !skipped.has(key)
                return (
                  <li key={key} className="flex items-start gap-3 px-6 py-3">
                    <Checkbox
                      id={key}
                      checked={checked}
                      disabled={running || state.status === 'done'}
                      onCheckedChange={(v) => toggle(step, v === true)}
                      className="mt-0.5"
                    />
                    <Icon className="mt-0.5 h-4 w-4 shrink-0 text-muted-foreground" />
                    <div className="min-w-0 flex-1 space-y-0.5">
                      <Label
                        htmlFor={key}
                        className="flex flex-wrap items-center gap-2 text-[13px] font-medium text-foreground"
                      >
                        {meta.label}
                        <code className="rounded bg-muted px-1 py-0.5 text-[11.5px] font-normal">
                          {step.id}
                        </code>
                        {info?.meta?.projectName && (
                          <span className="font-normal text-muted-foreground">
                            {formatProjectNameForDisplay(info.meta.projectName)}
                            {info.meta.organizationName &&
                              ` (${info.meta.organizationName})`}
                          </span>
                        )}
                      </Label>
                      <p className="text-[12px] text-muted-foreground">
                        {KIND_HINT[step.kind]}
                      </p>
                      {state.status === 'failed' && (
                        <p className="text-[12px] text-destructive">
                          {state.message}
                        </p>
                      )}
                    </div>
                    <StepBadge
                      state={state}
                      loading={info?.loading}
                      alreadyBlocked={info?.blocked}
                      paused={info?.paused}
                    />
                  </li>
                )
              })}
            </ul>

            <div className="space-y-2 border-t border-border px-6 py-4">
              <Label htmlFor="apply-reason">Reason (optional)</Label>
              <Textarea
                id="apply-reason"
                value={reason}
                onChange={(e) => setReason(e.target.value)}
                rows={2}
                maxLength={BLOCK_APPLY_REASON_MAX}
                disabled={running}
                placeholder="Recorded on every block for the audit trail; not shown to the customer."
                className="resize-none border-border bg-background text-[13px] text-foreground placeholder:text-muted-foreground focus:border-border focus:ring-0"
              />
            </div>

            <div className="flex items-center justify-end gap-2 border-t border-border bg-muted/30 px-6 py-4">
              <Button
                type="button"
                size="sm"
                variant="destructive"
                className="h-9 text-[13px]"
                disabled={running || finished || pending.length === 0}
                onClick={() => setConfirmOpen(true)}
              >
                {running && <Loader2 className="h-3.5 w-3.5 animate-spin" />}
                Apply blocks
              </Button>
            </div>
          </section>
        )}
      </div>

      <Dialog open={confirmOpen} onOpenChange={setConfirmOpen}>
        <DialogContent
          className="sm:max-w-md"
          overlayClassName="bg-black/60 backdrop-blur-sm"
        >
          <DialogHeader>
            <DialogTitle className="flex items-center gap-2">
              <ShieldAlert className="h-4 w-4 text-destructive" />
              Apply blocks
            </DialogTitle>
            <DialogDescription>
              {pending.length === 1
                ? 'This applies 1 block. It takes effect immediately.'
                : `This applies ${pending.length} blocks. They take effect immediately.`}
            </DialogDescription>
          </DialogHeader>
          <ul className="max-h-48 space-y-1 overflow-auto rounded-md border border-border bg-muted/40 p-3 text-[12px]">
            {pending.map((s) => (
              <li key={stepKey(s)} className="flex gap-2">
                <span className="text-muted-foreground">{KIND_META[s.kind].label}</span>
                <code className="break-all">{s.id}</code>
              </li>
            ))}
          </ul>
          <div className="flex justify-end gap-2">
            <Button
              type="button"
              variant="outline"
              size="sm"
              className="h-9 text-[13px]"
              onClick={() => setConfirmOpen(false)}
            >
              Cancel
            </Button>
            <Button
              type="button"
              variant="destructive"
              size="sm"
              className="h-9 text-[13px]"
              onClick={handleApply}
            >
              Apply blocks
            </Button>
          </div>
        </DialogContent>
      </Dialog>
    </ConsoleLayout>
  )
}

function StepBadge({
  state,
  loading,
  alreadyBlocked,
  paused,
}: {
  state: StepState
  loading?: boolean
  alreadyBlocked?: boolean
  paused?: boolean
}) {
  if (state.status === 'running') {
    return <Loader2 className="mt-0.5 h-4 w-4 shrink-0 animate-spin text-muted-foreground" />
  }
  if (state.status === 'done') {
    return <CheckCircle2 className="mt-0.5 h-4 w-4 shrink-0 text-green-600" />
  }
  if (state.status === 'failed') {
    return <AlertCircle className="mt-0.5 h-4 w-4 shrink-0 text-destructive" />
  }
  if (loading) {
    return <Loader2 className="mt-0.5 h-4 w-4 shrink-0 animate-spin text-muted-foreground" />
  }
  const label = alreadyBlocked ? 'Already blocked' : paused ? 'Paused' : null
  if (!label) return null
  return (
    <Badge
      variant="secondary"
      className={cn('h-5 shrink-0 px-1.5 text-[10.5px] font-normal')}
    >
      {label}
    </Badge>
  )
}

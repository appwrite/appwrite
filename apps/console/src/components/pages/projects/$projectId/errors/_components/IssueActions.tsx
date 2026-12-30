import { useState } from 'react'
import type { Models } from '@appwrite.io/console'
import { toast } from 'sonner'
import {
  CheckCircle2,
  ChevronDown,
  EyeOff,
  RotateCcw,
  UserRound,
} from 'lucide-react'
import { Button } from '@/components/ui/button'
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogHeader,
  DialogTitle,
} from '@/components/ui/dialog'
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuSeparator,
  DropdownMenuTrigger,
} from '@/components/ui/dropdown-menu'
import { Input } from '@/components/ui/input'
import { Label } from '@/components/ui/label'
import { DateTimePicker } from '@/components/global/shared/DateTimePicker'
import { MenuItemContent } from '@/components/global/shared/ContextMenuIcon'
import {
  useEscalationMembers,
  useUpdateIssue,
  type IssueChanges,
} from '@/lib/react-query/hooks'
import { getErrorMessage } from '@/lib/utils/error-formatting'
import { useT } from '@/lib/i18n/translate'

type Prompt = 'release' | 'date' | 'count' | null

/** Resolve, ignore and assign an issue, from its page header. */
export function IssueActions({
  projectId,
  organizationId,
  issue,
}: {
  projectId: string
  organizationId: string | undefined
  issue: Models.ErrorIssue
}) {
  const t = useT()
  const update = useUpdateIssue(projectId)
  const { members, memberName } = useEscalationMembers(organizationId)
  const [prompt, setPrompt] = useState<Prompt>(null)
  const [release, setRelease] = useState('')
  const [until, setUntil] = useState<string | null>(null)
  const [count, setCount] = useState('100')

  const apply = (changes: IssueChanges, success: string) =>
    update.mutate(
      { issueId: issue.$id, changes },
      {
        onSuccess: () => {
          toast.success(t(success))
          setPrompt(null)
        },
        onError: (error) => toast.error(getErrorMessage(error)),
      },
    )

  const open = (next: Prompt) => {
    setRelease(issue.lastRelease)
    setUntil(null)
    setCount('100')
    setPrompt(next)
  }

  const countValue = Number(count)
  const canConfirm =
    !update.isPending &&
    (prompt === 'release'
      ? release.trim() !== ''
      : prompt === 'date'
        ? !!until
        : Number.isInteger(countValue) && countValue > 0)

  const confirm = () => {
    if (!canConfirm) return
    if (prompt === 'release') {
      apply(
        { status: 'resolved', resolvedInRelease: release.trim() },
        'Issue resolved',
      )
    } else if (prompt === 'date') {
      apply({ status: 'ignored', ignoreUntil: until! }, 'Issue ignored')
    } else {
      apply({ status: 'ignored', ignoreCount: countValue }, 'Issue ignored')
    }
  }

  return (
    <div className="flex flex-wrap items-center gap-2">
      {issue.status === 'unresolved' ? (
        <>
          <DropdownMenu>
            <DropdownMenuTrigger asChild>
              <Button
                variant="outline"
                size="sm"
                className="h-8 text-[13px]"
                disabled={update.isPending}
              >
                <CheckCircle2 className="me-1.5 h-3.5 w-3.5" />
                {t('Resolve')}
                <ChevronDown className="ms-1.5 h-3.5 w-3.5" />
              </Button>
            </DropdownMenuTrigger>
            <DropdownMenuContent align="end" className="w-56">
              <DropdownMenuItem
                onClick={() => apply({ status: 'resolved' }, 'Issue resolved')}
              >
                <MenuItemContent icon={CheckCircle2}>
                  {t('Resolve')}
                </MenuItemContent>
              </DropdownMenuItem>
              <DropdownMenuItem onClick={() => open('release')}>
                <MenuItemContent icon={CheckCircle2}>
                  {t('Resolve in release')}
                </MenuItemContent>
              </DropdownMenuItem>
            </DropdownMenuContent>
          </DropdownMenu>
          <DropdownMenu>
            <DropdownMenuTrigger asChild>
              <Button
                variant="outline"
                size="sm"
                className="h-8 text-[13px]"
                disabled={update.isPending}
              >
                <EyeOff className="me-1.5 h-3.5 w-3.5" />
                {t('Ignore')}
                <ChevronDown className="ms-1.5 h-3.5 w-3.5" />
              </Button>
            </DropdownMenuTrigger>
            <DropdownMenuContent align="end" className="w-56">
              <DropdownMenuItem onClick={() => open('date')}>
                <MenuItemContent icon={EyeOff}>
                  {t('Until a date')}
                </MenuItemContent>
              </DropdownMenuItem>
              <DropdownMenuItem onClick={() => open('count')}>
                <MenuItemContent icon={EyeOff}>
                  {t('Until more events arrive')}
                </MenuItemContent>
              </DropdownMenuItem>
              <DropdownMenuItem
                onClick={() => apply({ status: 'muted' }, 'Issue muted')}
              >
                <MenuItemContent icon={EyeOff}>{t('Forever')}</MenuItemContent>
              </DropdownMenuItem>
            </DropdownMenuContent>
          </DropdownMenu>
        </>
      ) : (
        <Button
          variant="outline"
          size="sm"
          className="h-8 text-[13px]"
          disabled={update.isPending}
          onClick={() => apply({ status: 'unresolved' }, 'Issue reopened')}
        >
          <RotateCcw className="me-1.5 h-3.5 w-3.5" />
          {issue.status === 'muted' ? t('Unmute') : t('Unresolve')}
        </Button>
      )}

      <DropdownMenu>
        <DropdownMenuTrigger asChild>
          <Button
            variant="outline"
            size="sm"
            className="h-8 max-w-[14rem] text-[13px]"
            disabled={update.isPending}
          >
            <UserRound className="me-1.5 h-3.5 w-3.5 shrink-0" />
            <span className="truncate">
              {issue.assigneeId ? memberName(issue.assigneeId) : t('Assign')}
            </span>
            <ChevronDown className="ms-1.5 h-3.5 w-3.5 shrink-0" />
          </Button>
        </DropdownMenuTrigger>
        <DropdownMenuContent
          align="end"
          className="max-h-80 w-64 overflow-y-auto"
        >
          {members.map((member) => (
            <DropdownMenuItem
              key={member.userId}
              onClick={() =>
                apply({ assigneeId: member.userId }, 'Issue assigned')
              }
            >
              <MenuItemContent icon={UserRound}>
                <span className="truncate">{member.name}</span>
              </MenuItemContent>
            </DropdownMenuItem>
          ))}
          {issue.assigneeId ? (
            <>
              {members.length > 0 ? <DropdownMenuSeparator /> : null}
              <DropdownMenuItem
                onClick={() => apply({ assigneeId: '' }, 'Issue unassigned')}
              >
                <MenuItemContent icon={UserRound}>
                  {t('Unassign')}
                </MenuItemContent>
              </DropdownMenuItem>
            </>
          ) : null}
        </DropdownMenuContent>
      </DropdownMenu>

      <Dialog
        open={prompt !== null}
        onOpenChange={(next) => {
          if (!next) setPrompt(null)
        }}
      >
        <DialogContent className="sm:max-w-md p-0">
          <form
            onSubmit={(event) => {
              event.preventDefault()
              confirm()
            }}
          >
            <DialogHeader className="px-6 pt-6 pb-4 text-left">
              <DialogTitle>
                {prompt === 'release'
                  ? t('Resolve in release')
                  : t('Ignore issue')}
              </DialogTitle>
              <DialogDescription className="text-[13px] mt-2">
                {prompt === 'release'
                  ? t(
                      'Only events from this release or a later one reopen the issue.',
                    )
                  : prompt === 'date'
                    ? t(
                        'The issue reopens if it happens again after this date.',
                      )
                    : t('The issue reopens once this many more events arrive.')}
              </DialogDescription>
            </DialogHeader>
            <div className="border-t border-border" />
            <div className="px-6 py-4 space-y-2">
              {prompt === 'release' ? (
                <>
                  <Label htmlFor="issue-release">{t('Release')}</Label>
                  <Input
                    id="issue-release"
                    value={release}
                    onChange={(event) => setRelease(event.target.value)}
                    maxLength={128}
                    placeholder="1.4.3"
                    autoFocus
                  />
                </>
              ) : prompt === 'date' ? (
                <>
                  <Label htmlFor="issue-ignore-until">{t('Until')}</Label>
                  <DateTimePicker
                    id="issue-ignore-until"
                    value={until}
                    onChange={setUntil}
                    min={new Date()}
                    timeZoneMode="preferred"
                    className="w-full"
                  />
                </>
              ) : (
                <>
                  <Label htmlFor="issue-ignore-count">{t('Events')}</Label>
                  <Input
                    id="issue-ignore-count"
                    type="number"
                    min={1}
                    step={1}
                    value={count}
                    onChange={(event) => setCount(event.target.value)}
                    autoFocus
                  />
                </>
              )}
            </div>
            <div className="px-6 py-4 border-t border-border bg-muted/30 flex flex-col-reverse gap-2 sm:flex-row sm:justify-end">
              <Button
                type="button"
                variant="outline"
                onClick={() => setPrompt(null)}
              >
                {t('Cancel')}
              </Button>
              <Button type="submit" disabled={!canConfirm}>
                {prompt === 'release' ? t('Resolve') : t('Ignore')}
              </Button>
            </div>
          </form>
        </DialogContent>
      </Dialog>
    </div>
  )
}

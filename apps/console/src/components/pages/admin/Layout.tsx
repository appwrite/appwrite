import { useCallback, useEffect, useRef, useState } from 'react'
import { useQuery } from '@tanstack/react-query'
import {
  Outlet,
  useLocation,
  useNavigate,
  useRouterState,
} from '@tanstack/react-router'
import { AppwriteException } from '@appwrite.io/console'
import { UnmatchedNotFound } from '@/components/error/NotFound'
import { Eye, EyeOff, ShieldCheck, UserPlus } from 'lucide-react'
import { RequireAuth } from '@/components/global/auth/RequireAuth'
import { ConsoleLayout } from '@/components/global/layout/ConsoleLayout'
import { PhotoAvatar } from '@/components/global/shared/Avatar'
import { EmptyState } from '@/components/global/shared/EmptyState'
import { ImpersonateConsoleUserDialog } from '@/components/global/shared/ImpersonateConsoleUserDialog'
import { RESOURCE_CARD_BASE_CLASSNAME } from '@/components/pages/projects/$projectId/shared/ResourceCard'
import { Button } from '@/components/ui/button'
import { ToggleGroup, ToggleGroupItem } from '@/components/ui/toggle-group'
import {
  Tooltip,
  TooltipContent,
  TooltipProvider,
  TooltipTrigger,
} from '@/components/ui/tooltip'
import { useConsoleImpersonationRevision } from '@/hooks/use-console-impersonation-revision'
import { useKeyboardShortcut } from '@/hooks/use-keyboard-shortcuts'
import { performExitConsoleImpersonation } from '@/lib/console-impersonation-exit'
import { isOperatorAccount, type OperatorAccount } from '@/lib/operator-account'
import { adminStaffQueryOptions } from '@/lib/react-query/hooks/admin'
import { consoleAccountQueryOptions } from '@/lib/react-query/hooks/auth'
import { cn } from '@/lib/utils'
import { AdminActionHost } from './actions/ActionHost'
import { RailLayout, SplitLayout } from './_components/Columns'
import { OperationsNav } from './_components/OperationsNav'
import { AdminRail, focusAdminSearch } from './_components/Rail'
import { ThreatQueueProvider, ThreatSheet } from './_components/ThreatsTable'
import { useAdminSearch } from './_components/use-admin-search'

type AdminView = 'explorer' | 'operations'

const EXPLORER_PREFIXES = [
  '/admin/explorer',
  '/admin/users/',
  '/admin/organizations/',
  '/admin/projects/',
]

function viewOf(pathname: string): AdminView {
  return EXPLORER_PREFIXES.some((prefix) => pathname.startsWith(prefix))
    ? 'explorer'
    : 'operations'
}

/**
 * `/admin`: the operators' explorer over Appwrite Cloud, laid out like the
 * partners workspace. Explorer finds a user, an organization or a project and
 * shows it; Operations holds the queues and staff. Any page opens an action
 * from its URL (`?action=`), so other systems can link straight to one.
 */
export function AdminLayout() {
  const revision = useConsoleImpersonationRevision()
  const account = useQuery(consoleAccountQueryOptions({ revision }))

  // To anyone who is not staff, signed in or not, Admin is a path that does
  // not exist: no sign-in prompt, no "operators only" page.
  if (account.isPending) return null
  if (
    (account.isError && !needsMoreFactors(account.error)) ||
    (account.data && !isOperatorAccount(account.data as OperatorAccount))
  ) {
    return <UnmatchedNotFound />
  }

  return (
    <RequireAuth>
      {({ account }) => <AdminGate account={account as OperatorAccount} />}
    </RequireAuth>
  )
}

/** Signed in, with a second factor still to give: let sign-in finish first. */
function needsMoreFactors(error: unknown) {
  return (
    error instanceof AppwriteException &&
    error.type === 'user_more_factors_required'
  )
}

function AdminGate({ account }: { account: OperatorAccount | undefined }) {
  if (!isOperatorAccount(account)) {
    return <UnmatchedNotFound />
  }

  if (account?.impersonatorUserId) {
    return <StopImpersonating />
  }

  return <AdminWorkspace />
}

function AdminWorkspace() {
  const navigate = useNavigate()
  const location = useLocation()
  // The toggle answers at once; the columns follow the page on screen, so
  // the old page never shows inside the other view's columns while the new
  // one loads.
  const toggled = viewOf(location.pathname)
  const shown = useRouterState({
    select: (s) => s.resolvedLocation?.pathname ?? s.location.pathname,
  })
  const view = viewOf(shown)
  const href = location.href
  // Where each view was left, so the toggle goes back to it.
  const last = useRef<Record<AdminView, string>>({
    explorer: '/admin/explorer',
    operations: '/admin',
  })
  useEffect(() => {
    last.current[toggled] = href
  }, [toggled, href])

  const setView = useCallback(
    (next: AdminView) => {
      if (next === toggled) return
      void navigate({ href: last.current[next] })
    },
    [navigate, toggled],
  )

  useKeyboardShortcut('/', focusAdminSearch)

  return (
    <ConsoleLayout
      showFooter
      footer={{ separator: false }}
      fixedLayout
      containerClassName="org-layout-container"
      header={{ headerTitleSuffix: 'Admin' }}
    >
      <ThreatQueueProvider>
        <TooltipProvider delayDuration={0}>
          <div className="flex h-full min-h-0 min-w-0 flex-1 flex-col overflow-hidden bg-background">
            <AdminHeader view={toggled} onViewChange={setView} />
            <div className="min-h-0 flex-1 px-3 pb-2 pt-2">
              <div
                className={cn(
                  RESOURCE_CARD_BASE_CLASSNAME,
                  'relative flex h-full min-h-0 min-w-0',
                )}
              >
                {/* The explorer column stays in both views, so switching views
                    only changes the column beside it: nothing slides or moves. */}
                <RailLayout sidebar={<AdminRail />}>
                  {view === 'operations' ? (
                    <SplitLayout sidebar={<OperationsNav />}>
                      <Outlet />
                    </SplitLayout>
                  ) : (
                    <Outlet />
                  )}
                </RailLayout>
              </div>
            </div>
          </div>
        </TooltipProvider>
        <ThreatSheet />
      </ThreatQueueProvider>
      <AdminActionHost />
    </ConsoleLayout>
  )
}

/**
 * The row above the workspace, as in partners: who this is for on the start,
 * the view toggle in the middle, and the staff on the end.
 */
function AdminHeader({
  view,
  onViewChange,
}: {
  view: AdminView
  onViewChange: (view: AdminView) => void
}) {
  return (
    <div className="grid min-h-16 shrink-0 grid-cols-[minmax(0,1fr)_auto_minmax(0,1fr)] items-center gap-3 px-4 pb-2 pt-4">
      <div className="flex min-w-0 items-center gap-2.5">
        <span className="flex h-8 w-8 shrink-0 items-center justify-center rounded-full border border-border bg-muted/40">
          <ShieldCheck className="h-4 w-4 text-muted-foreground" />
        </span>
        <h1 className="m-0 min-w-0 truncate text-[14px] font-semibold leading-tight text-foreground">
          Admin
        </h1>
      </div>
      <ToggleGroup
        type="single"
        variant="outline"
        size="sm"
        value={view}
        onValueChange={(next) => {
          if (next === 'explorer' || next === 'operations') onViewChange(next)
        }}
        aria-label="Admin view"
      >
        <ToggleGroupItem value="explorer" className="min-w-[6.5rem] cursor-pointer px-5">
          Explorer
        </ToggleGroupItem>
        <ToggleGroupItem value="operations" className="min-w-[6.5rem] cursor-pointer px-5">
          Operations
        </ToggleGroupItem>
      </ToggleGroup>
      <div className="flex h-8 min-w-0 items-center justify-end gap-3">
        <StaffStack />
        <ImpersonateButton />
      </div>
    </div>
  )
}

const STAFF_AVATARS = 2
const AVATAR_FRAME = 'relative h-8 w-8 shrink-0 rounded-full ring-2 ring-background'

/**
 * The first staff members, as partners shows its members, a link to all of
 * them, and Add staff.
 */
function StaffStack() {
  const navigate = useNavigate()
  const { openAction } = useAdminSearch()
  const staff = useQuery(adminStaffQueryOptions('', { page: 1, limit: STAFF_AVATARS }))
  const people = (staff.data?.items ?? []).slice(0, STAFF_AVATARS)
  const more = Math.max(0, (staff.data?.total ?? 0) - people.length)

  return (
    <>
      <button
        type="button"
        onClick={() => void navigate({ to: '/admin/staff' })}
        // Fixed width: avatars and the +N chip fill it as they load, and the
        // button beside it stays put.
        className="flex h-8 w-20 cursor-pointer items-center justify-end -space-x-2 rounded-full focus:outline-none focus-visible:ring-2 focus-visible:ring-ring"
        aria-label="Staff"
      >
        {staff.isPending
          ? Array.from({ length: STAFF_AVATARS }, (_, index) => (
              <span
                key={index}
                className={cn(AVATAR_FRAME, 'animate-pulse bg-muted')}
                style={{ zIndex: STAFF_AVATARS - index }}
              />
            ))
          : people.map((person, index) => (
              <Tooltip key={person.$id}>
                <TooltipTrigger asChild>
                  <span className={AVATAR_FRAME} style={{ zIndex: STAFF_AVATARS + 1 - index }}>
                    <PhotoAvatar
                      userId={person.$id}
                      name={person.name || person.email}
                      size="md"
                      className="h-full w-full"
                    />
                  </span>
                </TooltipTrigger>
                <TooltipContent>{person.name || person.email}</TooltipContent>
              </Tooltip>
            ))}
        {more > 0 ? (
          <span
            className={cn(
              AVATAR_FRAME,
              'flex items-center justify-center bg-muted text-[11px] font-medium leading-none tabular-nums text-foreground/80',
            )}
          >
            +{more}
          </span>
        ) : null}
      </button>
      <Button
        size="sm"
        variant="outline"
        className="h-8 cursor-pointer gap-2 border-border text-[13px] text-muted-foreground hover:bg-accent hover:text-foreground"
        onClick={() => openAction('staff')}
      >
        <UserPlus className="h-3.5 w-3.5" />
        Add staff
      </Button>
    </>
  )
}

/** Opens the Console as any user, from the same picker as the account menu. */
function ImpersonateButton() {
  const [open, setOpen] = useState(false)
  return (
    <>
      <Button
        size="sm"
        variant="outline"
        className="h-8 cursor-pointer gap-2 border-border text-[13px] text-muted-foreground hover:bg-accent hover:text-foreground"
        onClick={() => setOpen(true)}
      >
        <Eye className="h-3.5 w-3.5" />
        Impersonate
      </Button>
      <ImpersonateConsoleUserDialog open={open} onOpenChange={setOpen} />
    </>
  )
}

function StopImpersonating() {
  const [stopping, setStopping] = useState(false)
  return (
    <AdminMessage
      icon={EyeOff}
      title="Stop impersonating to use Admin"
      description="Admin acts as your own operator account, not as the user you are impersonating."
      action={
        <Button
          size="sm"
          className="h-9 text-[13px]"
          disabled={stopping}
          onClick={() => {
            setStopping(true)
            void performExitConsoleImpersonation()
          }}
        >
          Stop impersonating
        </Button>
      }
    />
  )
}

function AdminMessage({
  icon,
  title,
  description,
  action,
}: {
  icon: React.ComponentType<{ className?: string }>
  title: string
  description: string
  action?: React.ReactNode
}) {
  return (
    <ConsoleLayout header={{ headerTitleSuffix: 'Admin' }}>
      <div className="flex min-h-[60vh] items-center justify-center px-6">
        <EmptyState
          icon={icon}
          title={title}
          description={description}
          action={action}
          isEmpty
        />
      </div>
    </ConsoleLayout>
  )
}

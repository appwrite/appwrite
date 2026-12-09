import { useCallback, useEffect, useRef, useState } from 'react'
import { useQuery } from '@tanstack/react-query'
import { Outlet, useLocation, useNavigate } from '@tanstack/react-router'
import { EyeOff, ShieldCheck, UserPlus } from 'lucide-react'
import { RequireAuth } from '@/components/global/auth/RequireAuth'
import { ConsoleLayout } from '@/components/global/layout/ConsoleLayout'
import { PhotoAvatar } from '@/components/global/shared/Avatar'
import { EmptyState } from '@/components/global/shared/EmptyState'
import { RESOURCE_CARD_BASE_CLASSNAME } from '@/components/pages/projects/$projectId/shared/ResourceCard'
import { Button } from '@/components/ui/button'
import { ToggleGroup, ToggleGroupItem } from '@/components/ui/toggle-group'
import {
  Tooltip,
  TooltipContent,
  TooltipProvider,
  TooltipTrigger,
} from '@/components/ui/tooltip'
import { useKeyboardShortcut } from '@/hooks/use-keyboard-shortcuts'
import { performExitConsoleImpersonation } from '@/lib/console-impersonation-exit'
import { isOperatorAccount, type OperatorAccount } from '@/lib/operator-account'
import { adminStaffQueryOptions } from '@/lib/react-query/hooks/admin'
import { cn } from '@/lib/utils'
import { AdminActionHost } from './actions/ActionHost'
import { RailLayout, SplitLayout } from './_components/Columns'
import { OperationsNav } from './_components/OperationsNav'
import { AdminRail, focusAdminSearch } from './_components/Rail'
import { ThreatSheet } from './_components/ThreatsTable'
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
  return (
    <RequireAuth>
      {({ account }) => <AdminGate account={account as OperatorAccount} />}
    </RequireAuth>
  )
}

function AdminGate({ account }: { account: OperatorAccount | undefined }) {
  if (!isOperatorAccount(account)) {
    return (
      <AdminMessage
        icon={ShieldCheck}
        title="Admin is for Appwrite operators"
        description="This account does not have operator access."
      />
    )
  }

  if (account?.impersonatorUserId) {
    return <StopImpersonating />
  }

  return <AdminWorkspace />
}

function AdminWorkspace() {
  const navigate = useNavigate()
  const location = useLocation()
  const view = viewOf(location.pathname)
  const href = location.href
  // Where each view was left, so the toggle goes back to it.
  const last = useRef<Record<AdminView, string>>({
    explorer: '/admin/explorer',
    operations: '/admin',
  })
  useEffect(() => {
    last.current[view] = href
  }, [view, href])

  const setView = useCallback(
    (next: AdminView) => {
      if (next === view) return
      void navigate({ href: last.current[next] })
    },
    [navigate, view],
  )

  useKeyboardShortcut('/', () => {
    if (view !== 'explorer') setView('explorer')
    focusAdminSearch()
  })

  return (
    <ConsoleLayout
      showFooter
      footer={{ separator: false }}
      fixedLayout
      containerClassName="org-layout-container"
      header={{ headerTitleSuffix: 'Admin' }}
    >
      <TooltipProvider delayDuration={0}>
        <div className="flex h-full min-h-0 min-w-0 flex-1 flex-col overflow-hidden bg-background">
          <AdminHeader view={view} onViewChange={setView} />
          <div className="min-h-0 flex-1 px-3 pb-2 pt-2">
            <div
              className={cn(
                RESOURCE_CARD_BASE_CLASSNAME,
                'relative flex h-full min-h-0 min-w-0',
              )}
            >
              <RailLayout visible={view === 'explorer'} sidebar={<AdminRail />}>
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
        <div className="min-w-0">
          <h1 className="m-0 truncate text-[14px] font-semibold leading-tight text-foreground">
            Admin
          </h1>
          <p className="truncate text-[12px] leading-tight text-muted-foreground">
            Appwrite Cloud
          </p>
        </div>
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
        className="flex h-8 cursor-pointer items-center -space-x-2 rounded-full focus:outline-none focus-visible:ring-2 focus-visible:ring-ring"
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

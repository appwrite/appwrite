import { useState } from 'react'
import { Outlet } from '@tanstack/react-router'
import { EyeOff, ShieldCheck } from 'lucide-react'
import { RequireAuth } from '@/components/global/auth/RequireAuth'
import { ConsoleLayout } from '@/components/global/layout/ConsoleLayout'
import { EmptyState } from '@/components/global/shared/EmptyState'
import { RESOURCE_CARD_BASE_CLASSNAME } from '@/components/pages/projects/$projectId/shared/ResourceCard'
import { Button } from '@/components/ui/button'
import {
  ResizableHandle,
  ResizablePanel,
  ResizablePanelGroup,
} from '@/components/ui/resizable'
import { performExitConsoleImpersonation } from '@/lib/console-impersonation-exit'
import { verticalPanelResizeHandleClass } from '@/lib/layout/horizontal-resize'
import { isOperatorAccount, type OperatorAccount } from '@/lib/operator-account'
import { cn } from '@/lib/utils'
import { AdminActionHost } from './actions/ActionHost'
import { AdminRail } from './_components/Rail'
import { ThreatSheet } from './_components/ThreatsTable'

/**
 * `/admin`: the operators' explorer over Appwrite Cloud. The rail searches and
 * keeps queues, pins and recents; the page beside it shows a user, an
 * organization, a project or a queue. Any page opens an action from its URL
 * (`?action=`), so other systems can link straight to one.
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

  return (
    <ConsoleLayout fixedLayout header={{ headerTitleSuffix: 'Admin' }}>
      <div className="flex h-full min-h-0 min-w-0 flex-1 flex-col overflow-hidden bg-background">
        <div className="min-h-0 flex-1 px-3 pb-2 pt-2">
          <div
            className={cn(
              RESOURCE_CARD_BASE_CLASSNAME,
              'relative flex h-full min-h-0 min-w-0',
            )}
          >
            <ResizablePanelGroup
              direction="horizontal"
              autoSaveId="admin-explorer"
              className="h-full min-h-0 min-w-0 flex-1"
            >
              <ResizablePanel
                defaultSize={20}
                minSize={14}
                maxSize={34}
                className="min-w-0"
              >
                <AdminRail />
              </ResizablePanel>
              <ResizableHandle className={verticalPanelResizeHandleClass()} />
              <ResizablePanel defaultSize={80} minSize={50} className="min-w-0">
                <div className="@container/admin flex h-full min-h-0 min-w-0 flex-col overflow-hidden">
                  <Outlet />
                </div>
              </ResizablePanel>
            </ResizablePanelGroup>
          </div>
        </div>
      </div>
      <ThreatSheet />
      <AdminActionHost />
    </ConsoleLayout>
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

import type { ReactNode } from 'react'
import { Copy, FileJson, LayoutList, StopCircle } from 'lucide-react'
import {
  ContextMenu,
  ContextMenuContent,
  ContextMenuItem,
  ContextMenuSeparator,
  ContextMenuTrigger,
} from '@/components/ui/context-menu'
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuSeparator,
  DropdownMenuTrigger,
} from '@/components/ui/dropdown-menu'
import {
  Tooltip,
  TooltipContent,
  TooltipProvider,
  TooltipTrigger,
} from '@/components/ui/tooltip'
import { MenuItemContent } from '@/components/global/shared/ContextMenuIcon'
import { RowActionsMenuTrigger } from '@/components/global/shared/RowActionsMenuTrigger'
import type { MongoCurrentOp } from '@/lib/mongo/commands'
import { formatShell } from '@/lib/mongo/ejson'
import {
  mongoCommandPreview,
  mongoConnectionLabel,
  serializeMongoConnection,
} from '@/lib/mongo/metrics'
import { copyToClipboard } from '@/lib/utils/context-menu'
import { useT } from '@/lib/i18n/translate'

type MongoConnectionMenuProps = {
  operation: MongoCurrentOp
  /** Why the connection's operation can't be killed; unset when it can. */
  killDisabledReason?: string
  onOpenDetails: () => void
  onKill: () => void
}

/** A disabled item takes no pointer events, so its tooltip sits on a wrapper. */
function DisabledReason({
  reason,
  children,
}: {
  reason?: string
  children: ReactNode
}) {
  if (!reason) return children
  return (
    <TooltipProvider delayDuration={0}>
      <Tooltip>
        <TooltipTrigger asChild>
          <div>{children}</div>
        </TooltipTrigger>
        <TooltipContent side="left" className="max-w-xs text-[12px]">
          <p>{reason}</p>
        </TooltipContent>
      </Tooltip>
    </TooltipProvider>
  )
}

function ConnectionMenuItems({
  operation,
  killDisabledReason,
  onOpenDetails,
  onKill,
  Item,
  Separator,
}: MongoConnectionMenuProps & {
  Item: typeof DropdownMenuItem | typeof ContextMenuItem
  Separator: typeof DropdownMenuSeparator | typeof ContextMenuSeparator
}) {
  const t = useT()
  const command = mongoCommandPreview(operation)
  return (
    <>
      <Item onSelect={onOpenDetails}>
        <MenuItemContent icon={LayoutList}>{t('Overview')}</MenuItemContent>
      </Item>
      <Separator />
      <Item
        onSelect={() =>
          void copyToClipboard(
            t('Connection ID'),
            mongoConnectionLabel(operation),
          )
        }
      >
        <MenuItemContent icon={Copy}>{t('Copy connection ID')}</MenuItemContent>
      </Item>
      {command ? (
        <Item
          onSelect={() =>
            void copyToClipboard(t('Command'), formatShell(command))
          }
        >
          <MenuItemContent icon={Copy}>{t('Copy command')}</MenuItemContent>
        </Item>
      ) : null}
      <Item
        onSelect={() =>
          void copyToClipboard('JSON', serializeMongoConnection(operation))
        }
      >
        <MenuItemContent icon={FileJson}>{t('Copy as JSON')}</MenuItemContent>
      </Item>
      <Separator />
      <DisabledReason reason={killDisabledReason}>
        <Item disabled={Boolean(killDisabledReason)} onSelect={onKill}>
          <MenuItemContent icon={StopCircle}>
            {t('Kill operation')}
          </MenuItemContent>
        </Item>
      </DisabledReason>
    </>
  )
}

export function MongoConnectionRowActionsMenu(props: MongoConnectionMenuProps) {
  return (
    <DropdownMenu>
      <DropdownMenuTrigger asChild>
        <RowActionsMenuTrigger onClick={(event) => event.stopPropagation()} />
      </DropdownMenuTrigger>
      <DropdownMenuContent align="end" className="w-52">
        <ConnectionMenuItems
          {...props}
          Item={DropdownMenuItem}
          Separator={DropdownMenuSeparator}
        />
      </DropdownMenuContent>
    </DropdownMenu>
  )
}

export function MongoConnectionContextMenu({
  children,
  ...props
}: MongoConnectionMenuProps & { children: ReactNode }) {
  return (
    <ContextMenu>
      <ContextMenuTrigger asChild>{children}</ContextMenuTrigger>
      <ContextMenuContent className="w-52">
        <ConnectionMenuItems
          {...props}
          Item={ContextMenuItem}
          Separator={ContextMenuSeparator}
        />
      </ContextMenuContent>
    </ContextMenu>
  )
}

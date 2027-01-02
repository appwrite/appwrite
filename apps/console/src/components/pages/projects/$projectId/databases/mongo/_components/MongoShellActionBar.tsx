import type { ReactNode } from 'react'
import { Bookmark, Braces, Loader2, Play, Redo2, Undo2 } from 'lucide-react'
import { SqlEditorExplainActions } from '@/components/pages/projects/$projectId/databases/_components/SqlEditorExplainActions'
import type { SqlQueryPlanMode } from '@/components/pages/projects/$projectId/databases/_components/sql-query-plan-mode'
import { Button } from '@/components/ui/button'
import {
  Tooltip,
  TooltipContent,
  TooltipTrigger,
} from '@/components/ui/tooltip'
import { usePlatform } from '@/hooks/use-keyboard-shortcuts'
import { formatDisplayKeys } from '@/lib/keyboard-shortcuts/display'
import {
  MYSQL_SQL_ANALYZE_SHORTCUT_RAW,
  MYSQL_SQL_EXPLAIN_SHORTCUT_RAW,
  MYSQL_SQL_FORMAT_SHORTCUT_RAW,
  MYSQL_SQL_REDO_SHORTCUT_RAW,
  MYSQL_SQL_RUN_SHORTCUT_RAW,
  MYSQL_SQL_SAVE_SHORTCUT_RAW,
  MYSQL_SQL_UNDO_SHORTCUT_RAW,
} from '@/lib/mysql-sql-editor-shortcuts'
import { cn } from '@/lib/utils'
import {
  MYSQL_RUN_QUERY_PLAY_ICON_CLASS,
  MYSQL_SQL_EDITOR_SURFACE_CLASS,
} from '../../mysql/_components/mysql-chrome'
import { useT } from '@/lib/i18n/translate'

function ActionDivider() {
  return <div className="mx-0.5 h-5 w-px shrink-0 bg-border/80" aria-hidden />
}

function ShortcutTooltip({
  enabled,
  disabledReason,
  enabledLabel,
  children,
}: {
  enabled: boolean
  disabledReason?: string
  enabledLabel: string
  children: ReactNode
}) {
  return (
    <Tooltip>
      <TooltipTrigger asChild>
        <span className="inline-flex">{children}</span>
      </TooltipTrigger>
      <TooltipContent side="top" sideOffset={6} className="text-[12px]">
        {enabled ? enabledLabel : disabledReason}
      </TooltipContent>
    </Tooltip>
  )
}

/** The shell's actions, laid out like the SQL editors' action bar. */
export function MongoShellActionBar({
  hasScript,
  hasSelection,
  canUndo,
  canRedo,
  isRunning,
  isExplaining,
  activePlanMode,
  savedName,
  runDisabledReason,
  onUndo,
  onRedo,
  onSave,
  onFormat,
  onRun,
  onExplain,
  onAnalyze,
}: {
  hasScript: boolean
  hasSelection: boolean
  canUndo: boolean
  canRedo: boolean
  isRunning: boolean
  isExplaining: boolean
  activePlanMode: SqlQueryPlanMode | null
  /** The saved script the tab came from; Save updates it. */
  savedName?: string
  /** Set when the database cannot run commands now. */
  runDisabledReason?: string
  onUndo: () => void
  onRedo: () => void
  onSave: () => void
  onFormat: () => void
  onRun: () => void
  onExplain: () => void
  onAnalyze: () => void
}) {
  const t = useT()
  const { isMac } = usePlatform()
  const keys = (raw: string) => formatDisplayKeys(raw, isMac).join('')
  const isBusy = isRunning || isExplaining
  const canRun = hasScript && !isBusy && !runDisabledReason
  const busyReason = isRunning
    ? t('The script is running.')
    : isExplaining
      ? t('The plan is loading.')
      : undefined
  const emptyReason = t('Write a statement first.')

  return (
    <div
      className={cn(
        'shrink-0 border-t border-border px-4 py-2.5 sm:px-6',
        MYSQL_SQL_EDITOR_SURFACE_CLASS,
      )}
    >
      <div className="flex items-center justify-between gap-2">
        <div className="flex items-center gap-0.5">
          <ShortcutTooltip
            enabled={canUndo}
            disabledReason={t('Nothing to undo.')}
            enabledLabel={`${t('Undo')} (${keys(MYSQL_SQL_UNDO_SHORTCUT_RAW)})`}
          >
            <Button
              type="button"
              variant="ghost"
              size="sm"
              className="h-8 w-8 p-0 text-muted-foreground hover:bg-muted/70 hover:text-foreground"
              onMouseDown={(event) => event.preventDefault()}
              onClick={onUndo}
              disabled={!canUndo}
              aria-label={t('Undo')}
            >
              <Undo2 className="h-3.5 w-3.5 shrink-0" />
            </Button>
          </ShortcutTooltip>
          <ShortcutTooltip
            enabled={canRedo}
            disabledReason={t('Nothing to redo.')}
            enabledLabel={`${t('Redo')} (${keys(MYSQL_SQL_REDO_SHORTCUT_RAW)})`}
          >
            <Button
              type="button"
              variant="ghost"
              size="sm"
              className="h-8 w-8 p-0 text-muted-foreground hover:bg-muted/70 hover:text-foreground"
              onMouseDown={(event) => event.preventDefault()}
              onClick={onRedo}
              disabled={!canRedo}
              aria-label={t('Redo')}
            >
              <Redo2 className="h-3.5 w-3.5 shrink-0" />
            </Button>
          </ShortcutTooltip>
        </div>
        <div className="flex items-center gap-1">
          <ShortcutTooltip
            enabled={hasScript}
            disabledReason={emptyReason}
            enabledLabel={`${savedName ? `${t('Update')} “${savedName}”` : t('Save script')} (${keys(MYSQL_SQL_SAVE_SHORTCUT_RAW)})`}
          >
            <Button
              type="button"
              variant="ghost"
              size="sm"
              className="h-8 gap-1.5 px-2.5 text-[12px] font-medium text-muted-foreground hover:bg-muted/70 hover:text-foreground"
              onClick={onSave}
              disabled={!hasScript}
            >
              <Bookmark className="h-3.5 w-3.5 shrink-0" />
              {t('Save')}
            </Button>
          </ShortcutTooltip>
          <ActionDivider />
          <ShortcutTooltip
            enabled={hasScript}
            disabledReason={emptyReason}
            enabledLabel={`${t('Format script')} (${keys(MYSQL_SQL_FORMAT_SHORTCUT_RAW)})`}
          >
            <Button
              type="button"
              variant="ghost"
              size="sm"
              className="h-8 gap-1.5 px-2.5 text-[12px] font-medium text-muted-foreground hover:bg-muted/70 hover:text-foreground"
              onClick={onFormat}
              disabled={!hasScript}
            >
              <Braces className="h-3.5 w-3.5 shrink-0" />
              {t('Format query')}
            </Button>
          </ShortcutTooltip>
          <ActionDivider />
          <SqlEditorExplainActions
            canExplain={canRun}
            isExplaining={isExplaining}
            isRunning={isRunning}
            activeMode={activePlanMode}
            onExplain={onExplain}
            onAnalyze={onAnalyze}
            explainShortcut={keys(MYSQL_SQL_EXPLAIN_SHORTCUT_RAW)}
            analyzeShortcut={keys(MYSQL_SQL_ANALYZE_SHORTCUT_RAW)}
            explainDisabledTooltip={
              canRun
                ? undefined
                : (runDisabledReason ?? busyReason ?? emptyReason)
            }
          />
          <ActionDivider />
          <ShortcutTooltip
            enabled={canRun}
            disabledReason={runDisabledReason ?? busyReason ?? emptyReason}
            enabledLabel={`${hasSelection ? t('Run selection') : t('Run')} (${keys(MYSQL_SQL_RUN_SHORTCUT_RAW)})`}
          >
            <Button
              type="button"
              variant="brandCta"
              size="sm"
              className="h-8 gap-1.5 px-3 text-[12px] font-semibold shadow-sm"
              onClick={onRun}
              disabled={!canRun}
            >
              {isRunning ? (
                <Loader2 className="h-3.5 w-3.5 shrink-0 animate-spin" />
              ) : (
                <Play className={MYSQL_RUN_QUERY_PLAY_ICON_CLASS} />
              )}
              {hasSelection ? t('Run selection') : t('Run')}
            </Button>
          </ShortcutTooltip>
        </div>
      </div>
    </div>
  )
}

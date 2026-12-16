import { useCallback, useEffect, useMemo, useRef, useState } from 'react'
import type * as Monaco from 'monaco-editor'
import type { editor } from 'monaco-editor'
import { toast } from 'sonner'
import { useAuth } from '@/components/global/auth/RequireAuth'
import { ServiceHeader } from '@/components/pages/projects/$projectId/shared/ServiceHeader'
import { useConsoleProfile } from '@/hooks/use-console-profile'
import { canSaveTeamFilters } from '@/lib/console-access-checks'
import { useT } from '@/lib/i18n/translate'
import {
  parseShellScript,
  ShellParseError,
  type ShellStatement,
} from '@/lib/mongo/ejson'
import {
  formatShellScript,
  MongoShellError,
  planStatement,
  shellCollection,
  type MongoShellContext,
  type MongoShellOutput as Output,
  type MongoShellStep,
} from '@/lib/mongo/shell'
import {
  mongoDatabaseName,
  useMongoCollections,
  useMongoDatabase,
  useMongoSavedScripts,
  useMongoShellHistory,
  useRunMongoShellCommand,
} from '@/lib/react-query/hooks'
import { useOrganizationScopes } from '@/lib/react-query/hooks/organizations'
import { useProject } from '@/lib/react-query/hooks/projects'
import { randomUUID } from '@/lib/random-uuid'
import { getErrorMessage } from '@/lib/utils/error-formatting'
import { cn } from '@/lib/utils'
import { MYSQL_SQL_EDITOR_SURFACE_CLASS } from '../mysql/_components/mysql-chrome'
import { MysqlSqlEditorContainer } from '../mysql/MysqlSqlEditorContainer'
import { useDatabaseOperationsLock } from '../_components/DatabaseOperationsLockContext'
import type { SqlQueryPlanMode } from '../_components/sql-query-plan-mode'
import { MongoCodeEditor } from './_components/MongoCodeEditor'
import { MongoShellActionBar } from './_components/MongoShellActionBar'
import {
  useMongoShell,
  type MongoShellBlock,
} from './_components/MongoShellContext'
import { MongoShellOutput } from './_components/MongoShellOutput'
import { MongoShellTabBar } from './_components/MongoShellTabBar'
import { SaveMongoScriptDialog } from './_components/SaveMongoScriptDialog'

/** Results kept per tab; older ones scroll away like a terminal's. */
const MAX_BLOCKS = 100

/** The script to run: the selection when there is one, else everything. */
type Target = { text: string; base: number; cursor: number }

function errorMessage(error: unknown): string {
  if (error instanceof ShellParseError) {
    // The block points at the error in the editor, so the message drops the position.
    const at = error.message.lastIndexOf(' (line ')
    return at === -1 ? error.message : error.message.slice(0, at)
  }
  if (error instanceof MongoShellError) return error.message
  return getErrorMessage(error)
}

function errorOffset(error: unknown): number | null {
  if (error instanceof ShellParseError || error instanceof MongoShellError)
    return error.offset
  return null
}

/** The line of `text` around `offset`, for an error that has no statement. */
function lineAt(text: string, offset: number): string {
  const start = text.lastIndexOf('\n', offset - 1) + 1
  const end = text.indexOf('\n', offset)
  return text.slice(start, end === -1 ? text.length : end).trim()
}

/** The statement the cursor is in, or the closest one before it. */
function statementAt(
  statements: ShellStatement[],
  offset: number,
): ShellStatement | undefined {
  let found: ShellStatement | undefined
  for (const statement of statements) {
    if (statement.start <= offset) found = statement
    if (offset <= statement.end) break
  }
  return found ?? statements[0]
}

export function MongoShellPage({
  projectId,
  databaseId,
  collection,
}: {
  projectId: string
  databaseId: string
  collection?: string
}) {
  const t = useT()
  const { account } = useAuth()
  const { project } = useProject(projectId)
  const teamId = project?.teamId ?? null
  const { features } = useConsoleProfile()
  const { access } = useOrganizationScopes(teamId ?? undefined)
  const canSaveTeam = canSaveTeamFilters(access, features)
  const { isOperationsLocked, operationsLockTooltip } =
    useDatabaseOperationsLock()

  const { database } = useMongoDatabase(projectId, databaseId)
  const databaseName = mongoDatabaseName(database)
  const { data: collections } = useMongoCollections(projectId, databaseId)
  const collectionNames = useMemo(
    () => (collections ?? []).map((item) => item.name),
    [collections],
  )

  const shell = useMongoShell()
  const { activeTab, updateTab, openScript, setPanel } = shell
  const scripts = useMongoSavedScripts(databaseId, account, teamId)
  const { recordRun } = useMongoShellHistory(databaseId, account)
  const runCommand = useRunMongoShellCommand(projectId, databaseId)

  const [headerCollapsed, setHeaderCollapsed] = useState(false)
  const [saveOpen, setSaveOpen] = useState(false)
  const [running, setRunning] = useState<'run' | SqlQueryPlanMode | null>(null)
  const [planMode, setPlanMode] = useState<SqlQueryPlanMode | null>(null)
  const [canUndo, setCanUndo] = useState(false)
  const [canRedo, setCanRedo] = useState(false)
  const [hasSelection, setHasSelection] = useState(false)
  const editorRef = useRef<editor.IStandaloneCodeEditor | null>(null)

  const context = useMemo<MongoShellContext>(
    () => ({ databaseName }),
    [databaseName],
  )
  const hasScript = activeTab.script.trim().length > 0

  // "Open in shell" on a collection starts a tab on it. Leaving the
  // collection's shell link clears the guard, so opening it again works.
  const openedRef = useRef<string | null>(null)
  useEffect(() => {
    if (!collection) {
      openedRef.current = null
      return
    }
    if (openedRef.current === collection) return
    openedRef.current = collection
    openScript({
      script: `${shellCollection(collection)}.find({})\n`,
      title: collection,
    })
  }, [collection, openScript])

  useEffect(() => {
    setCanUndo(false)
    setCanRedo(false)
    setHasSelection(false)
    setPlanMode(null)
  }, [activeTab.id])

  // The action whose results are arriving; only one runs at a time.
  const runRef = useRef('')

  const appendBlock = useCallback(
    (tabId: string, block: Omit<MongoShellBlock, 'id' | 'run' | 'ranAt'>) => {
      const full: MongoShellBlock = {
        ...block,
        id: randomUUID(),
        run: runRef.current,
        ranAt: Date.now(),
      }
      updateTab(tabId, (tab) => ({
        blocks: [...tab.blocks, full].slice(-MAX_BLOCKS),
      }))
    },
    [updateTab],
  )

  const execute = useCallback(
    async (
      step: MongoShellStep,
    ): Promise<{ output: Output; durationMs: number }> => {
      const started = performance.now()
      const execution = await runCommand.mutateAsync({ command: step.command })
      return {
        output: step.read(execution.rows),
        durationMs: execution.durationMs ?? performance.now() - started,
      }
    },
    [runCommand],
  )

  const target = useCallback((): Target => {
    const instance = editorRef.current
    const model = instance?.getModel()
    const script = activeTab.script
    if (!instance || !model)
      return { text: script, base: 0, cursor: script.length }
    const cursor = model.getOffsetAt(
      instance.getPosition() ?? { lineNumber: 1, column: 1 },
    )
    const selection = instance.getSelection()
    if (selection && !selection.isEmpty()) {
      const base = model.getOffsetAt(selection.getStartPosition())
      return {
        text: model.getValueInRange(selection),
        base,
        cursor: Math.max(0, cursor - base),
      }
    }
    return { text: model.getValue(), base: 0, cursor }
  }, [activeTab.script])

  const run = useCallback(async () => {
    if (running || isOperationsLocked) return
    const { text, base } = target()
    if (!text.trim()) return
    const tabId = activeTab.id
    let more = activeTab.more
    runRef.current = randomUUID()
    setPlanMode(null)
    setRunning('run')
    try {
      let statements: ShellStatement[]
      try {
        statements = parseShellScript(text)
      } catch (error) {
        const offset = errorOffset(error) ?? 0
        appendBlock(tabId, {
          statement: lineAt(text, offset),
          offset: base + offset,
          error: errorMessage(error),
        })
        return
      }
      for (const statement of statements) {
        const block = {
          statement: statement.text,
          offset: base + statement.start,
        }
        try {
          const plan = planStatement(statement, context)
          if (plan.kind === 'clear') {
            more = null
            updateTab(tabId, () => ({ blocks: [], more: null }))
            continue
          }
          if (plan.kind === 'local') {
            appendBlock(tabId, { ...block, output: plan.output })
            continue
          }
          const step = plan.kind === 'more' ? more : plan.step
          if (!step) {
            throw new MongoShellError(
              t(
                'There is nothing more to show. Run a find() or aggregate() first.',
              ),
              statement.start,
            )
          }
          const { output, durationMs } = await execute(step)
          more = output.type === 'documents' ? output.more : null
          const next = more
          updateTab(tabId, () => ({ more: next }))
          appendBlock(tabId, { ...block, output, durationMs })
        } catch (error) {
          more = null
          updateTab(tabId, () => ({ more: null }))
          const offset = errorOffset(error)
          appendBlock(tabId, {
            ...block,
            offset: offset === null ? block.offset : base + offset,
            error: errorMessage(error),
          })
          // Like a script in mongosh, a run stops at its first error.
          break
        }
      }
      recordRun(text)
    } finally {
      setRunning(null)
    }
  }, [
    activeTab.id,
    activeTab.more,
    appendBlock,
    context,
    execute,
    isOperationsLocked,
    recordRun,
    running,
    t,
    target,
    updateTab,
  ])

  const showMore = useCallback(async () => {
    const step = activeTab.more
    if (!step || running) return
    const tabId = activeTab.id
    runRef.current = randomUUID()
    setRunning('run')
    try {
      const { output, durationMs } = await execute(step)
      const more = output.type === 'documents' ? output.more : null
      updateTab(tabId, () => ({ more }))
      appendBlock(tabId, { statement: 'it', offset: 0, output, durationMs })
    } catch (error) {
      updateTab(tabId, () => ({ more: null }))
      appendBlock(tabId, {
        statement: 'it',
        offset: 0,
        error: errorMessage(error),
      })
    } finally {
      setRunning(null)
    }
  }, [activeTab.id, activeTab.more, appendBlock, execute, running, updateTab])

  const explain = useCallback(
    async (mode: SqlQueryPlanMode) => {
      if (running || isOperationsLocked) return
      const { text, base, cursor } = target()
      if (!text.trim()) return
      const tabId = activeTab.id
      runRef.current = randomUUID()
      setRunning(mode)
      setPlanMode(mode)
      let block = { statement: lineAt(text, cursor), offset: base + cursor }
      try {
        const statement = statementAt(parseShellScript(text), cursor)
        if (!statement) return
        block = { statement: statement.text, offset: base + statement.start }
        if (statement.kind !== 'expression') {
          throw new MongoShellError(
            t('Only database commands can be explained.'),
            statement.start,
          )
        }
        const verbosity = mode === 'analyze' ? 'executionStats' : 'queryPlanner'
        const explained: ShellStatement = {
          ...statement,
          calls: [
            ...statement.calls,
            { name: 'explain', args: [verbosity], offset: statement.end },
          ],
        }
        let plan
        try {
          plan = planStatement(explained, context)
        } catch (error) {
          // The added explain() is what failed: the method cannot be explained.
          if (
            !(error instanceof MongoShellError) ||
            error.offset < statement.end
          )
            throw error
          throw new MongoShellError(
            t(
              'Explain works with find, aggregate, count, distinct, update, delete and findOneAnd… statements.',
            ),
            statement.start,
          )
        }
        if (plan.kind !== 'run') {
          throw new MongoShellError(
            t('Only database commands can be explained.'),
            statement.start,
          )
        }
        const { output, durationMs } = await execute(plan.step)
        appendBlock(tabId, { ...block, output, durationMs })
      } catch (error) {
        const offset = errorOffset(error)
        appendBlock(tabId, {
          ...block,
          offset: offset === null ? block.offset : base + offset,
          error: errorMessage(error),
        })
      } finally {
        setRunning(null)
      }
    },
    [
      activeTab.id,
      appendBlock,
      context,
      execute,
      isOperationsLocked,
      running,
      t,
      target,
    ],
  )

  const replaceScript = useCallback(
    (script: string) => {
      const instance = editorRef.current
      const model = instance?.getModel()
      if (!instance || !model) {
        updateTab(activeTab.id, () => ({ script }))
        return
      }
      // An edit rather than a new value, so undo brings the old text back.
      instance.pushUndoStop()
      instance.executeEdits('mongo-shell', [
        { range: model.getFullModelRange(), text: script },
      ])
      instance.pushUndoStop()
      instance.focus()
    },
    [activeTab.id, updateTab],
  )

  // The editor's text, which can be ahead of the tab's while React catches up
  // with typing; a shortcut pressed right after a paste reads this.
  const currentScript = useCallback(
    () => editorRef.current?.getModel()?.getValue() ?? activeTab.script,
    [activeTab.script],
  )

  const format = useCallback(() => {
    const script = currentScript()
    try {
      const formatted = formatShellScript(script)
      if (formatted !== script) replaceScript(formatted)
    } catch (error) {
      toast.error(errorMessage(error))
    }
  }, [currentScript, replaceScript])

  const save = useCallback(async () => {
    const script = currentScript()
    if (!script.trim()) return
    const saved = activeTab.saved
    if (!saved) {
      setSaveOpen(true)
      return
    }
    try {
      await scripts.saveScript({
        id: saved.id,
        name: saved.name,
        script,
        level: saved.level,
      })
      toast.success(t('Script updated'))
    } catch (error) {
      toast.error(getErrorMessage(error))
    }
  }, [activeTab.saved, currentScript, scripts, t])

  const jump = useCallback((offset: number) => {
    const instance = editorRef.current
    const model = instance?.getModel()
    if (!instance || !model) return
    const position = model.getPositionAt(
      Math.min(offset, model.getValueLength()),
    )
    instance.setPosition(position)
    instance.revealPositionInCenterIfOutsideViewport(position)
    instance.focus()
  }, [])

  const insertExample = useCallback(
    (statement: string) => {
      const current = currentScript().trimEnd()
      replaceScript(current ? `${current}\n${statement}\n` : `${statement}\n`)
    },
    [currentScript, replaceScript],
  )

  // Monaco keeps the handlers it was first given, so its commands call the latest ones.
  const handlers = useRef({ run, save, format, explain })
  handlers.current = { run, save, format, explain }

  const handleMount = useCallback(
    (instance: editor.IStandaloneCodeEditor, monaco: typeof Monaco) => {
      editorRef.current = instance
      const { KeyMod, KeyCode } = monaco
      instance.addCommand(
        KeyMod.CtrlCmd | KeyCode.KeyS,
        () => void handlers.current.save(),
      )
      instance.addCommand(KeyMod.Shift | KeyMod.Alt | KeyCode.KeyF, () =>
        handlers.current.format(),
      )
      instance.addCommand(
        KeyMod.CtrlCmd | KeyMod.Shift | KeyCode.KeyE,
        () => void handlers.current.explain('explain'),
      )
      instance.addCommand(
        KeyMod.CtrlCmd | KeyMod.Shift | KeyCode.KeyA,
        () => void handlers.current.explain('analyze'),
      )
      const syncUndo = () => {
        const model = instance.getModel()
        setCanUndo(!!model?.canUndo())
        setCanRedo(!!model?.canRedo())
      }
      instance.onDidChangeModelContent(syncUndo)
      instance.onDidChangeCursorSelection((event) =>
        setHasSelection(!event.selection.isEmpty()),
      )
    },
    [],
  )

  const examples = useMemo(() => {
    const first = collectionNames[0]
    return [
      'show collections',
      ...(first
        ? [
            `${shellCollection(first)}.find().limit(5)`,
            `${shellCollection(first)}.countDocuments()`,
          ]
        : []),
      'db.stats()',
    ]
  }, [collectionNames])

  const validate = useCallback(
    (text: string) => {
      // Underline what would fail to plan too, not only what fails to parse.
      for (const statement of parseShellScript(text)) {
        try {
          planStatement(statement, context)
        } catch (error) {
          if (error instanceof MongoShellError)
            throw new ShellParseError(error.message, text, error.offset)
          throw error
        }
      }
    },
    [context],
  )

  return (
    <>
      <MysqlSqlEditorContainer
        className="h-full min-h-0 flex-1"
        editor={
          <div
            className="relative flex h-full min-h-0 flex-col"
            data-mongo-shell
          >
            <div className="relative z-20 shrink-0 overflow-hidden bg-background">
              <ServiceHeader
                title={t('Shell')}
                fullWidthBorder
                fullWidth
                hideTitle={headerCollapsed}
                contentAfterBorder={
                  <MongoShellTabBar
                    headerCollapsed={headerCollapsed}
                    onToggleHeaderCollapsed={() =>
                      setHeaderCollapsed((value) => !value)
                    }
                  />
                }
              />
            </div>
            <div
              className={cn(
                'flex min-h-0 flex-1 flex-col overflow-hidden',
                MYSQL_SQL_EDITOR_SURFACE_CLASS,
              )}
            >
              <div className="relative min-h-0 flex-1 overflow-hidden">
                <div className="absolute inset-0 overflow-hidden">
                  <MongoCodeEditor
                    key={activeTab.id}
                    value={activeTab.script}
                    onChange={(value) =>
                      updateTab(activeTab.id, () => ({ script: value }))
                    }
                    height="100%"
                    className="h-full rounded-none border-0"
                    collections={collectionNames}
                    validate={validate}
                    onSubmit={() => void handlers.current.run()}
                    onEditorMount={handleMount}
                    ariaLabel={t('Shell script')}
                  />
                </div>
              </div>
              <MongoShellActionBar
                hasScript={hasScript}
                hasSelection={hasSelection}
                canUndo={canUndo}
                canRedo={canRedo}
                isRunning={running === 'run'}
                isExplaining={running === 'explain' || running === 'analyze'}
                activePlanMode={planMode}
                savedName={activeTab.saved?.name}
                runDisabledReason={
                  isOperationsLocked ? operationsLockTooltip : undefined
                }
                onUndo={() =>
                  editorRef.current?.trigger('toolbar', 'undo', null)
                }
                onRedo={() =>
                  editorRef.current?.trigger('toolbar', 'redo', null)
                }
                onSave={() => void save()}
                onFormat={format}
                onRun={() => void run()}
                onExplain={() => void explain('explain')}
                onAnalyze={() => void explain('analyze')}
              />
            </div>
          </div>
        }
      >
        <MongoShellOutput
          blocks={activeTab.blocks}
          hasMore={!!activeTab.more}
          isRunning={running !== null}
          onShowMore={() => void showMore()}
          onJump={jump}
          onClear={() =>
            updateTab(activeTab.id, () => ({ blocks: [], more: null }))
          }
          onExample={insertExample}
          examples={examples}
          projectId={projectId}
          databaseId={databaseId}
        />
      </MysqlSqlEditorContainer>
      <SaveMongoScriptDialog
        open={saveOpen}
        onOpenChange={setSaveOpen}
        script={activeTab.script}
        scripts={scripts}
        canSaveTeam={canSaveTeam}
        onSaved={(saved) => {
          updateTab(activeTab.id, () => ({ saved, title: saved.name }))
          setPanel('scripts')
        }}
      />
    </>
  )
}

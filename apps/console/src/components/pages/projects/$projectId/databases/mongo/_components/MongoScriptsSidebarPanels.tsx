import { useMemo, useState } from 'react'
import { Loader2, Search, Trash2, X } from 'lucide-react'
import { toast } from 'sonner'
import { useAuth } from '@/components/global/auth/RequireAuth'
import { DateTooltip } from '@/components/global/shared/DateTooltip'
import { Button } from '@/components/ui/button'
import { Input } from '@/components/ui/input'
import { ToggleGroup, ToggleGroupItem } from '@/components/ui/toggle-group'
import { useConsoleProfile } from '@/hooks/use-console-profile'
import { canSaveTeamFilters } from '@/lib/console-access-checks'
import { useT } from '@/lib/i18n/translate'
import {
  useMongoSavedScripts,
  useMongoShellHistory,
  type MongoSavedScriptLevel,
} from '@/lib/react-query/hooks/mongo-shell'
import { useOrganizationScopes } from '@/lib/react-query/hooks/organizations'
import { useProject } from '@/lib/react-query/hooks/projects'
import { cn } from '@/lib/utils'
import { getErrorMessage } from '@/lib/utils/error-formatting'
import { parseShellScript } from '@/lib/mongo/shell'
import type { SavedMongoScript } from '@/lib/user-prefs-keys'
import { useMongoShell } from './MongoShellContext'

/**
 * The first statement of a script on one line, for lists: a formatted chain
 * or pipeline reads `db.orders.find(…).sort(…)` instead of `db.orders`.
 */
function scriptPreview(script: string): string {
  let text: string | undefined
  try {
    text = parseShellScript(script)[0]?.text
  } catch {
    // A script that does not parse shows its first line as written.
  }
  const lines = (text ?? script)
    .split('\n')
    .map((line) => line.trim())
    .filter((line) => line && !line.startsWith('//'))
  // A chained call joins its line without a space, so the head reads as written.
  return lines.reduce(
    (joined, line) =>
      joined && !line.startsWith('.')
        ? `${joined} ${line}`
        : `${joined}${line}`,
    '',
  )
}

function matches(search: string, ...parts: string[]): boolean {
  const needle = search.trim().toLowerCase()
  return !needle || parts.some((part) => part.toLowerCase().includes(needle))
}

function SearchField({
  value,
  onChange,
  placeholder,
}: {
  value: string
  onChange: (value: string) => void
  placeholder: string
}) {
  const t = useT()
  return (
    <div className="relative min-w-0 flex-1">
      <Search className="pointer-events-none absolute start-2.5 top-1/2 h-3.5 w-3.5 -translate-y-1/2 text-muted-foreground" />
      <Input
        type="text"
        value={value}
        onChange={(event) => onChange(event.target.value)}
        placeholder={placeholder}
        className="h-8 ps-8 pe-8 text-[13px]"
        aria-label={placeholder}
      />
      {value ? (
        <Button
          type="button"
          variant="ghost"
          size="icon"
          className="absolute end-0.5 top-1/2 h-7 w-7 -translate-y-1/2 text-muted-foreground"
          aria-label={t('Clear search')}
          onClick={() => onChange('')}
        >
          <X className="h-3.5 w-3.5" />
        </Button>
      ) : null}
    </div>
  )
}

/** Saved scripts, yours or your team's, like the SQL editors' saved queries. */
export function MongoScriptsSidebarPanel({
  projectId,
  databaseId,
}: {
  projectId: string
  databaseId: string
}) {
  const t = useT()
  const { account } = useAuth()
  const { project } = useProject(projectId)
  const teamId = project?.teamId ?? null
  const { features } = useConsoleProfile()
  const { access } = useOrganizationScopes(teamId ?? undefined)
  const canSaveTeam = canSaveTeamFilters(access, features)
  const { tabs, activeTab, openScript } = useMongoShell()
  const scripts = useMongoSavedScripts(databaseId, account, teamId)
  const [level, setLevel] = useState<MongoSavedScriptLevel>('user')
  const [search, setSearch] = useState('')
  const [deletingId, setDeletingId] = useState<string | null>(null)

  const list = level === 'team' ? scripts.teamScripts : scripts.userScripts
  const shown = useMemo(
    () => list.filter((script) => matches(search, script.name, script.script)),
    [list, search],
  )

  const remove = async (script: SavedMongoScript) => {
    setDeletingId(script.id)
    try {
      await scripts.deleteScript({ id: script.id, level })
      toast.success(t('Script deleted'))
    } catch (error) {
      toast.error(getErrorMessage(error))
    } finally {
      setDeletingId(null)
    }
  }

  const openTabs = new Set(
    tabs.flatMap((tab) =>
      tab.saved && tab.saved.level === level ? [tab.saved.id] : [],
    ),
  )

  return (
    <div className="flex min-h-0 flex-1 flex-col pt-2">
      <div className="shrink-0 pb-2">
        <SearchField
          value={search}
          onChange={setSearch}
          placeholder={t('Search scripts...')}
        />
      </div>
      <div className="min-h-0 flex-1 overflow-y-auto">
        {shown.length > 0 ? (
          <div className="space-y-0.5">
            {shown.map((script) => {
              const selected =
                activeTab.saved?.id === script.id &&
                activeTab.saved.level === level
              return (
                <div
                  key={script.id}
                  className={cn(
                    'group flex items-center gap-1 rounded-md transition-colors',
                    selected
                      ? 'bg-background text-foreground shadow-sm'
                      : 'text-muted-foreground hover:bg-background/70 hover:text-foreground',
                  )}
                >
                  <button
                    type="button"
                    onClick={() =>
                      openScript({
                        script: script.script,
                        title: script.name,
                        saved: { id: script.id, level, name: script.name },
                      })
                    }
                    className="flex min-w-0 flex-1 cursor-pointer flex-col px-3 py-2 text-start"
                    title={script.script}
                  >
                    <span className="flex min-w-0 items-center gap-1.5">
                      <span className="truncate text-[13px] font-medium text-foreground">
                        {script.name}
                      </span>
                      {openTabs.has(script.id) && !selected ? (
                        <span className="shrink-0 text-[10px] text-muted-foreground">
                          {t('Open in tab')}
                        </span>
                      ) : null}
                    </span>
                    <span
                      dir="ltr"
                      className="truncate font-mono text-[11px] text-muted-foreground"
                    >
                      {scriptPreview(script.script)}
                    </span>
                  </button>
                  {level === 'user' || canSaveTeam ? (
                    <button
                      type="button"
                      onClick={() => void remove(script)}
                      disabled={scripts.isDeleting}
                      className="me-2 flex h-7 w-7 shrink-0 items-center justify-center rounded-md text-muted-foreground opacity-0 transition-all hover:bg-muted hover:text-foreground group-hover:opacity-100 focus-visible:opacity-100 disabled:opacity-50"
                      aria-label={`${t('Delete')} ${script.name}`}
                    >
                      {deletingId === script.id ? (
                        <Loader2 className="h-3 w-3 animate-spin" />
                      ) : (
                        <Trash2 className="h-3 w-3" />
                      )}
                    </button>
                  ) : null}
                </div>
              )
            })}
          </div>
        ) : (
          <p className="px-2 py-1 text-[12px] text-muted-foreground">
            {search.trim()
              ? t('No scripts match your search.')
              : level === 'team'
                ? t('No team scripts yet.')
                : t(
                    'No saved scripts yet. Save a script from the shell to see it here.',
                  )}
          </p>
        )}
      </div>
      {scripts.hasTeamLevel ? (
        <div className="shrink-0 border-t border-border pt-2">
          <ToggleGroup
            type="single"
            variant="outline"
            value={level}
            onValueChange={(value) => {
              if (value === 'user' || value === 'team') {
                setSearch('')
                setLevel(value)
              }
            }}
            className="w-full"
            aria-label={t('Saved script scope')}
          >
            <ToggleGroupItem
              value="user"
              className="h-9 flex-1 text-[12px] font-medium data-[state=on]:bg-background data-[state=on]:text-foreground"
            >
              {t('For me')}
            </ToggleGroupItem>
            <ToggleGroupItem
              value="team"
              className="h-9 flex-1 text-[12px] font-medium data-[state=on]:bg-background data-[state=on]:text-foreground"
            >
              {t('For team')}
            </ToggleGroupItem>
          </ToggleGroup>
        </div>
      ) : null}
    </div>
  )
}

/** Recent runs; one opens in the shell again. */
export function MongoShellHistorySidebarPanel({
  databaseId,
}: {
  databaseId: string
}) {
  const t = useT()
  const { account } = useAuth()
  const { openScript } = useMongoShell()
  const { history, removeRun, clearHistory } = useMongoShellHistory(
    databaseId,
    account,
  )
  const [search, setSearch] = useState('')
  const shown = history.filter((entry) => matches(search, entry.script))

  if (history.length === 0) {
    return (
      <p className="px-2 py-3 text-[12px] text-muted-foreground">
        {t('No history yet. Run a script in the shell to see it here.')}
      </p>
    )
  }

  return (
    <div className="flex min-h-0 flex-1 flex-col pt-2">
      <div className="shrink-0 pb-2">
        <SearchField
          value={search}
          onChange={setSearch}
          placeholder={t('Search history...')}
        />
      </div>
      <div className="min-h-0 flex-1 space-y-0.5 overflow-y-auto">
        {shown.map((entry) => (
          <div
            key={entry.id}
            className="group flex items-center gap-1 rounded-md text-muted-foreground transition-colors hover:bg-background/70 hover:text-foreground"
          >
            <button
              type="button"
              onClick={() => openScript({ script: entry.script })}
              className="flex min-w-0 flex-1 cursor-pointer flex-col gap-0.5 px-3 py-2 text-start"
              title={entry.script}
            >
              <span
                dir="ltr"
                className="truncate font-mono text-[12px] font-medium text-foreground"
              >
                {scriptPreview(entry.script)}
              </span>
              <DateTooltip
                date={new Date(entry.ranAt).toISOString()}
                className="text-[11px] text-muted-foreground"
                disableTooltip
                live
              />
            </button>
            <button
              type="button"
              onClick={() => removeRun(entry.id)}
              className="me-2 flex h-7 w-7 shrink-0 items-center justify-center rounded-md text-muted-foreground opacity-0 transition-all hover:bg-muted hover:text-foreground group-hover:opacity-100 focus-visible:opacity-100"
              aria-label={t('Remove from history')}
            >
              <X className="h-3 w-3" />
            </button>
          </div>
        ))}
        {shown.length === 0 ? (
          <p className="px-2 py-1 text-[12px] text-muted-foreground">
            {t('No runs match your search.')}
          </p>
        ) : null}
      </div>
      <div className="shrink-0 border-t border-border pt-2">
        <Button
          type="button"
          variant="ghost"
          size="sm"
          className="h-7 w-full text-[12px] text-muted-foreground hover:text-foreground"
          onClick={clearHistory}
        >
          {t('Clear history')}
        </Button>
      </div>
    </div>
  )
}

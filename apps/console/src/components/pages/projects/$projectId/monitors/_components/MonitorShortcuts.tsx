import {
  createContext,
  useCallback,
  useContext,
  useMemo,
  useState,
  type ReactNode,
} from 'react'
import { Gauge } from 'lucide-react'
import { ContextMenuItem } from '@/components/ui/context-menu'
import { ContextMenuIcon } from '@/components/global/shared/ContextMenuIcon'
import type { ParsedMonitor, ProbeType } from '@/lib/appwrite/monitors'
import { canWriteMonitors } from '@/lib/console-access-checks'
import { useConsoleProfile } from '@/hooks/use-console-profile'
import {
  useMonitors,
  useOrganizationScopes,
  useProject,
} from '@/lib/react-query/hooks'
import { openDialogAfterOverlayCloses } from '@/lib/utils/overlay-lock'
import { useT } from '@/lib/i18n/translate'
import { CreateMonitor } from '../CreateMonitor'
import type { ProbeForm } from '../ProbeFields'
import type { RuleForm } from '../RuleFields'

type MonitorShortcuts = {
  /** The project's monitors; a chart draws the line of each watching what it shows. */
  monitors: readonly ParsedMonitor[]
  /** False where charts show what no monitor could watch, such as filtered usage. */
  charts: boolean
  /** Opens Create monitor filled in; absent where the viewer cannot create one. */
  onCreateMonitor?: (fields: Partial<RuleForm>) => void
  /** Opens Create monitor on a synthetic check filled in; absent where the viewer cannot create one. */
  onCreateProbe?: (type: ProbeType, fields: Partial<ProbeForm>) => void
}

/** What Create monitor opens on: a usage monitor, or a synthetic check. */
type CreateStart = {
  type: 'usage' | ProbeType
  initial?: Partial<RuleForm>
  probe?: Partial<ProbeForm>
}

const MonitorShortcutsContext = createContext<MonitorShortcuts | null>(null)

/** The project's monitor shortcuts; null where monitors are off. */
export function useMonitorShortcuts(): MonitorShortcuts | null {
  return useContext(MonitorShortcutsContext)
}

/**
 * Lets the charts and menus of a project's pages draw its monitors and create
 * new ones: a chart from a threshold, a menu for the resource it is on, a
 * domain row for its uptime.
 */
export function MonitorShortcutsProvider({
  projectId,
  children,
}: {
  projectId: string
  children: ReactNode
}) {
  const { features } = useConsoleProfile()
  const { project } = useProject(projectId)
  const { access } = useOrganizationScopes(project?.teamId)
  const shown = Boolean(features.alerts)
  const canCreate = shown && canWriteMonitors(access, features)
  const { monitors } = useMonitors(shown ? projectId : null)
  const [open, setOpen] = useState(false)
  const [start, setStart] = useState<CreateStart>({ type: 'usage' })

  const openCreateMonitor = useCallback((fields: Partial<RuleForm>) => {
    setStart({ type: 'usage', initial: fields })
    setOpen(true)
  }, [])

  const openCreateProbe = useCallback(
    (type: ProbeType, fields: Partial<ProbeForm>) => {
      setStart({ type, probe: fields })
      setOpen(true)
    },
    [],
  )

  const value = useMemo(
    () =>
      shown
        ? {
            monitors,
            charts: true,
            onCreateMonitor: canCreate ? openCreateMonitor : undefined,
            onCreateProbe: canCreate ? openCreateProbe : undefined,
          }
        : null,
    [shown, monitors, canCreate, openCreateMonitor, openCreateProbe],
  )

  return (
    <MonitorShortcutsContext.Provider value={value}>
      {children}
      {canCreate ? (
        <CreateMonitor
          open={open}
          onOpenChange={setOpen}
          projectId={projectId}
          initial={start.initial}
          initialType={start.type}
          initialProbe={start.probe}
        />
      ) : null}
    </MonitorShortcutsContext.Provider>
  )
}

/**
 * Turns chart thresholds off inside, where the charts show what no monitor
 * could watch. Menus keep their shortcuts.
 */
export function MonitorShortcutsScope({
  charts,
  children,
}: {
  charts: boolean
  children: ReactNode
}) {
  const shortcuts = useMonitorShortcuts()
  const value = useMemo(
    () => (shortcuts && !charts ? { ...shortcuts, charts } : shortcuts),
    [shortcuts, charts],
  )
  return (
    <MonitorShortcutsContext.Provider value={value}>
      {children}
    </MonitorShortcutsContext.Provider>
  )
}

/** A context menu's "Create monitor", filled in for what the menu is on. */
export function CreateMonitorMenuItem({
  fields,
}: {
  fields: Partial<RuleForm>
}) {
  const t = useT()
  const onCreateMonitor = useMonitorShortcuts()?.onCreateMonitor
  if (!onCreateMonitor) return null
  return (
    <ContextMenuItem
      onSelect={() =>
        openDialogAfterOverlayCloses(() => onCreateMonitor(fields))
      }
    >
      <ContextMenuIcon icon={Gauge} />
      {t('Create monitor')}
    </ContextMenuItem>
  )
}

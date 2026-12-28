import { useState } from 'react'
import { Loader2, Trash2 } from 'lucide-react'
import { toast } from 'sonner'
import { Button } from '@/components/ui/button'
import {
  clearCliTerminalCache,
  getCliTerminalCacheSummary,
} from '@/lib/cli-shell/clear-terminal-cache'
import { useConfirmDialog } from '@/hooks/use-confirm-dialog'
import { DEBUG_MENU_DIALOG_LAYER } from '@/lib/debug-menu-position'

export function DebugMenuTerminalPanel() {
  const summary = getCliTerminalCacheSummary()
  const [clearing, setClearing] = useState(false)
  const { confirm, confirmDialog } = useConfirmDialog(DEBUG_MENU_DIALOG_LAYER)

  const handleClearCache = async () => {
    const confirmed = await confirm({
      title: 'Clear terminal cache',
      description:
        'Clear the local terminal cache? The Appwrite CLI will be reinstalled on the next command.',
      confirmLabel: 'Clear cache',
      confirmVariant: 'destructive',
    })
    if (!confirmed) return

    setClearing(true)
    try {
      await clearCliTerminalCache()
      toast.success('Terminal cache cleared')
    } catch {
      toast.error('Failed to clear terminal cache')
    } finally {
      setClearing(false)
    }
  }

  return (
    <div className="space-y-4 px-1 py-1" aria-label="Terminal settings">
      <div className="space-y-2 rounded-lg px-3 py-2.5">
        <p className="text-[13px] font-medium text-foreground">Browser CLI cache</p>
        <p className="text-[11px] leading-relaxed text-[var(--network-globe-edge)]/80">
          The project terminal installs the Appwrite CLI in the browser and caches
          the install in IndexedDB so later commands start faster.
        </p>
      </div>

      <div className="space-y-2 rounded-lg border border-[color-mix(in_srgb,var(--network-globe-edge)_20%,var(--border))] bg-muted/40 px-3 py-3">
        <div className="flex items-center justify-between gap-3 text-[11px]">
          <span className="text-[var(--network-globe-edge)]/80">CLI version</span>
          <span className="font-medium text-foreground">
            {summary.version}
          </span>
        </div>
        <div className="flex items-center justify-between gap-3 text-[11px]">
          <span className="text-[var(--network-globe-edge)]/80">Package</span>
          <span className="font-medium text-foreground">
            {summary.packageName}
          </span>
        </div>
        <div className="flex items-center justify-between gap-3 text-[11px]">
          <span className="text-[var(--network-globe-edge)]/80">IndexedDB</span>
          <span className="font-medium text-foreground">
            {summary.indexedDb}
          </span>
        </div>
      </div>

      <div className="px-3">
        <Button
          type="button"
          variant="outline"
          size="sm"
          className="h-9 w-full border-[color-mix(in_srgb,var(--network-globe-edge)_30%,var(--border))] bg-transparent text-[13px] text-foreground hover:bg-[color-mix(in_srgb,var(--network-globe-edge)_12%,transparent)] hover:text-foreground"
          disabled={clearing}
          onClick={() => void handleClearCache()}
        >
          {clearing ? (
            <Loader2 className="me-1.5 h-3.5 w-3.5 animate-spin" />
          ) : (
            <Trash2 className="me-1.5 h-3.5 w-3.5" />
          )}
          Clear terminal cache
        </Button>
        <p className="mt-2 text-[11px] leading-relaxed text-[var(--network-globe-edge)]/70">
          Clears the cached CLI install and resets in-memory terminal runtimes. Open
          terminals will reinstall the CLI on the next command.
        </p>
      </div>
      {confirmDialog}
    </div>
  )
}

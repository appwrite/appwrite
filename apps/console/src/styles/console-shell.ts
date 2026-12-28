import './console-app.css'
import { reconcileShellStylesheets } from './shell-stylesheet-guard'

/**
 * Attaches the standalone Console stylesheet (`console-app.css`) to
 * Console/auth/app layout routes without emitting an empty facade chunk.
 */
export function markConsoleShell(): void {
  if (typeof document !== 'undefined') {
    document.documentElement.dataset.styleShell = 'console'
    reconcileShellStylesheets()
  }
}

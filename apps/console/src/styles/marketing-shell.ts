import './marketing.css'
import { reconcileShellStylesheets } from './shell-stylesheet-guard'

/**
 * Attaches the standalone marketing/docs stylesheet (`marketing.css`) to
 * marketing layout routes without emitting an empty facade chunk.
 */
export function markMarketingShell(): void {
  if (typeof document !== 'undefined') {
    document.documentElement.dataset.styleShell = 'marketing'
    reconcileShellStylesheets()
  }
}

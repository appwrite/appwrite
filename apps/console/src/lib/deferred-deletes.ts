/**
 * Deletes that wait a few seconds so they can be undone.
 *
 * While one waits, leaving the page asks first. A page that closes anyway
 * sends it with `keepalive`, so the browser finishes the request after the
 * page is gone and nothing the user deleted comes back.
 */

export const UNDO_WINDOW_MS = 6_000

type DeferredDelete = {
  timer: ReturnType<typeof setTimeout>
  run: () => void
  sendOnUnload: () => void
}

const pending = new Map<string, DeferredDelete>()
let listening = false

export function deferDelete(
  key: string,
  run: () => void,
  sendOnUnload: () => void,
): void {
  undoDelete(key)
  const timer = setTimeout(() => commitDelete(key), UNDO_WINDOW_MS)
  pending.set(key, { timer, run, sendOnUnload })
  syncListeners()
}

/** False when the delete already went out. */
export function undoDelete(key: string): boolean {
  const deferred = pending.get(key)
  if (!deferred) return false
  clearTimeout(deferred.timer)
  pending.delete(key)
  syncListeners()
  return true
}

export function commitDelete(key: string): void {
  const deferred = pending.get(key)
  if (!deferred) return
  clearTimeout(deferred.timer)
  pending.delete(key)
  syncListeners()
  deferred.run()
}

function onBeforeUnload(event: BeforeUnloadEvent) {
  event.preventDefault()
  event.returnValue = ''
}

function onPageHide() {
  for (const deferred of pending.values()) {
    clearTimeout(deferred.timer)
    deferred.sendOnUnload()
  }
  pending.clear()
  syncListeners()
}

function syncListeners() {
  const wanted = pending.size > 0
  if (wanted === listening) return
  listening = wanted
  if (wanted) {
    window.addEventListener('beforeunload', onBeforeUnload)
    window.addEventListener('pagehide', onPageHide)
  } else {
    window.removeEventListener('beforeunload', onBeforeUnload)
    window.removeEventListener('pagehide', onPageHide)
  }
}

import { Link, getRouteApi } from '@tanstack/react-router'
import { Bug, X } from 'lucide-react'
import { useEffect } from 'react'
import { setDebug, toggleDebug, useDebug } from '@/lib/prefs'
import { Generated } from './Time'

const root = getRouteApi('__root__')

/** The word that opens and closes the menu, typed anywhere but in a field. */
const WORD = 'pink'

/** Typing `pink` outside a text field toggles the debug menu. */
function useWord() {
  useEffect(() => {
    let typed = ''
    const onKey = (e: KeyboardEvent) => {
      const target = e.target as HTMLElement | null
      if (e.metaKey || e.ctrlKey || e.altKey || target?.closest('input, textarea, select, [contenteditable="true"]')) return
      if (e.key.length !== 1) return
      typed = (typed + e.key.toLowerCase()).slice(-WORD.length)
      if (typed !== WORD) return
      typed = ''
      toggleDebug()
    }
    window.addEventListener('keydown', onKey)
    return () => window.removeEventListener('keydown', onKey)
  }, [])
}

/**
 * The hidden debug menu, in purple like everything only it shows: the crates listed only while it is open
 * (`debug` in content/categories.json), and where the site's data comes from.
 */
export function DebugMenu() {
  useWord()
  const open = useDebug()
  const index = root.useLoaderData()
  if (!open || !index) return null
  const hidden = index.libraries.filter((l) => l.debug)
  return (
    <aside aria-label="Debug" className="fixed right-4 bottom-4 z-50 grid w-[280px] max-w-[calc(100vw-2rem)] gap-3 border border-debug-line bg-background p-4 text-[12.5px] shadow-lg">
      <div className="flex items-center justify-between gap-2">
        <span className="label flex items-center gap-2 text-debug">
          <Bug className="size-3.5" />
          Debug
        </span>
        <button type="button" onClick={() => setDebug(false)} aria-label="Close the debug menu" className="inline-flex size-6 items-center justify-center text-muted-foreground hover:text-debug">
          <X className="size-3.5" />
        </button>
      </div>
      <div className="grid gap-1.5">
        <span className="text-muted-foreground">Listed only while this menu is open:</span>
        <div className="flex flex-wrap gap-1.5">
          {hidden.map((l) =>
            l.rust ? (
              <Link key={l.slug} to="/$lib" params={{ lib: l.slug }} className="bg-debug-soft px-1.5 py-0.5 font-mono text-[11.5px] text-debug hover:underline">
                {l.rust.name}
              </Link>
            ) : (
              <span key={l.slug} className="bg-debug-soft px-1.5 py-0.5 font-mono text-[11.5px] text-debug">
                {l.php?.package ?? l.slug}
              </span>
            ),
          )}
        </div>
      </div>
      <div className="border-t border-border pt-2 font-mono text-[11px] text-muted-foreground">
        <Generated at={index.generated_at} commit={index.commit} commitDate={index.commit_date} />
      </div>
      <span className="font-mono text-[10.5px] text-muted-foreground">Type {WORD} to close.</span>
    </aside>
  )
}

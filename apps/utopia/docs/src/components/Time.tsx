import { createContext, useContext, useEffect, useState } from 'react'
import { commitUrl } from '@/lib/docs'
import { absolute, ago, day } from '@/lib/time'

/**
 * What time it is before the page hydrates: when the data was generated. The server and the first client render
 * both read it from the same data, so they write the same relative dates, and hydration changes none of them.
 */
export const Now = createContext<string | null>(null)

/** The reader's clock once hydrated, refreshed every minute; until then, `Now`'s time (`null` without one). */
function useNow() {
  const generated = useContext(Now)
  const [now, setNow] = useState<number | null>(null)
  useEffect(() => {
    setNow(Date.now())
    const timer = setInterval(() => setNow(Date.now()), 60_000)
    return () => clearInterval(timer)
  }, [])
  return now ?? (generated ? Date.parse(generated) : null)
}

/**
 * A date as readers think of it: relative ("3 days ago") with the absolute time on hover. The page is drawn
 * with it relative to when the data was generated, then to the reader's clock, which gives the same words unless a
 * day or more has passed since. With no generation time, the absolute day comes first.
 */
export function Time({ date, className }: { date: string | null | undefined; className?: string }) {
  const now = useNow()
  const text = now === null ? day(date) : ago(date, now)
  if (!text) return null
  return (
    <time dateTime={date ?? undefined} title={absolute(date)} className={className}>
      {text}
    </time>
  )
}

/**
 * When generated data was written and from which commit: "Data generated 2 hours ago · commit 907eb5b".
 * Older data has no generation time; the commit alone is shown then.
 */
export function Generated({ at, commit, commitDate, label = 'Data generated' }: { at?: string | null; commit?: string | null; commitDate?: string | null; label?: string }) {
  if (!at && !commit) return null
  return (
    <span>
      {at ? (
        <>
          {label} <Time date={at} />
        </>
      ) : null}
      {at && commit ? ' · ' : null}
      {commit ? (
        <>
          commit{' '}
          <a href={commitUrl(commit)} target="_blank" rel="noopener" className="font-mono hover:text-foreground hover:underline" title={commitDate ? `Committed ${absolute(commitDate)}` : undefined}>
            {commit}
          </a>
        </>
      ) : null}
    </span>
  )
}

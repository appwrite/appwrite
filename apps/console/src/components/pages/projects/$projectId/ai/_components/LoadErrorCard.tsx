import type { ReactNode } from 'react'
import { AlertCircle } from 'lucide-react'

interface LoadErrorCardProps {
  title: string
  /** What went wrong, as the API said it. */
  message: string
  /** Ways out: a retry, a link to where the cause can be fixed. */
  actions?: ReactNode
}

/** A list that could not be loaded, with the reason and what to do next. */
export function LoadErrorCard({ title, message, actions }: LoadErrorCardProps) {
  return (
    <div className="rounded-lg border border-destructive/30 bg-card px-6 py-10 text-center">
      <AlertCircle className="mx-auto h-9 w-9 text-destructive" />
      <h3 className="mt-4 text-[15px] font-semibold text-foreground">
        {title}
      </h3>
      <p className="mt-2 text-[13px] text-muted-foreground">{message}</p>
      {actions ? (
        <div className="mt-6 flex flex-wrap justify-center gap-2">
          {actions}
        </div>
      ) : null}
    </div>
  )
}

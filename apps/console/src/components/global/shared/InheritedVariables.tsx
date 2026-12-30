/**
 * Project variables a function or site inherits, shown below its own
 * variables: one tag per key, loaded a page at a time. A key the resource
 * sets itself is struck through, and its own row carries `OverridesProjectBadge`.
 */

import { useMemo } from 'react'
import { useInfiniteQuery } from '@tanstack/react-query'
import { Link } from '@tanstack/react-router'
import {
  ArrowUpRight,
  ChevronDown,
  Layers,
  Loader2,
  Lock,
  Pencil,
} from 'lucide-react'
import { cn } from '@/lib/utils'
import { useT } from '@/lib/i18n/translate'
import { projectVariablesInfiniteQueryOptions } from '@/lib/react-query/hooks'
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuTrigger,
} from '@/components/ui/dropdown-menu'
import {
  Tooltip,
  TooltipContent,
  TooltipTrigger,
} from '@/components/ui/tooltip'
import { MenuItemContent } from '@/components/global/shared/ContextMenuIcon'

interface InheritedVariablesProps {
  projectId: string
  /** Keys the function or site sets itself. */
  ownKeys: Set<string>
  /** Opens the create dialog with this key, to set a value for this resource. */
  onOverride: (key: string) => void
}

export function InheritedVariables({
  projectId,
  ownKeys,
  onOverride,
}: InheritedVariablesProps) {
  const t = useT()
  const { data, hasNextPage, fetchNextPage, isFetchingNextPage } =
    useInfiniteQuery(projectVariablesInfiniteQueryOptions(projectId))

  const variables = useMemo(
    () => data?.pages.flatMap((page) => page.variables) ?? [],
    [data],
  )
  const total = data?.pages[0]?.total ?? 0

  if (variables.length === 0) return null

  return (
    <section className="mt-6 border-t border-border pt-5">
      <div className="mb-2.5 flex items-center justify-between gap-2">
        <h4 className="flex items-center gap-2 text-[13px] font-medium text-foreground">
          {t('Inherited from project')}
          <span className="text-[12px] font-normal tabular-nums text-muted-foreground">
            {total}
          </span>
        </h4>
        <Link
          to="/projects/$projectId/settings/variables"
          params={{ projectId }}
          className="inline-flex items-center gap-1 text-[12px] text-muted-foreground transition-colors hover:text-foreground"
        >
          {t('Manage')}
          <ArrowUpRight className="h-3 w-3 icon-no-rtl-flip" />
        </Link>
      </div>
      <div className="flex flex-wrap items-center gap-1.5">
        {variables.map((variable) => {
          const overridden = ownKeys.has(variable.key)
          return (
            <DropdownMenu key={variable.$id}>
              <DropdownMenuTrigger asChild>
                <button
                  type="button"
                  dir="ltr"
                  title={overridden ? t('Overridden') : undefined}
                  className={cn(
                    'inline-flex h-6 max-w-full items-center gap-1 rounded-md px-2 font-mono text-[12px] transition-colors',
                    overridden
                      ? 'text-muted-foreground/70 line-through decoration-muted-foreground/40 hover:text-muted-foreground'
                      : 'bg-muted text-foreground/80 hover:bg-accent hover:text-foreground',
                  )}
                >
                  {variable.secret && !overridden && (
                    <Lock
                      className="h-3 w-3 shrink-0"
                      aria-label={t('Secret')}
                    />
                  )}
                  <span className="truncate">{variable.key}</span>
                </button>
              </DropdownMenuTrigger>
              <DropdownMenuContent align="start">
                {!overridden && (
                  <DropdownMenuItem onSelect={() => onOverride(variable.key)}>
                    <MenuItemContent icon={Pencil}>
                      {t('Override value')}
                    </MenuItemContent>
                  </DropdownMenuItem>
                )}
                <DropdownMenuItem asChild>
                  <Link
                    to="/projects/$projectId/settings/variables"
                    params={{ projectId }}
                  >
                    <MenuItemContent icon={ArrowUpRight}>
                      {t('Update project variable')}
                    </MenuItemContent>
                  </Link>
                </DropdownMenuItem>
              </DropdownMenuContent>
            </DropdownMenu>
          )
        })}
        {hasNextPage && (
          <button
            type="button"
            onClick={() => fetchNextPage()}
            disabled={isFetchingNextPage}
            className="inline-flex h-6 items-center gap-1 rounded-md px-1.5 text-[12px] text-muted-foreground transition-colors hover:text-foreground disabled:opacity-60"
          >
            {isFetchingNextPage ? (
              <Loader2 className="h-3 w-3 animate-spin" />
            ) : (
              <ChevronDown className="h-3 w-3" />
            )}
            {t('Show more')}
          </button>
        )}
      </div>
    </section>
  )
}

/** On a function or site variable whose key is also set on the project. */
export function OverridesProjectBadge() {
  const t = useT()
  return (
    <Tooltip>
      <TooltipTrigger asChild>
        <span className="inline-flex shrink-0 cursor-help items-center gap-1 text-[12px] text-muted-foreground">
          <Layers className="h-3 w-3" />
          {t('Overrides project')}
        </span>
      </TooltipTrigger>
      <TooltipContent side="top" className="max-w-[260px] text-[12px]">
        {t(
          'Used instead of the project variable with the same key. Delete it to use the project value again.',
        )}
      </TooltipContent>
    </Tooltip>
  )
}

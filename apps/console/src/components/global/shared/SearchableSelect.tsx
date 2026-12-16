/**
 * Searchable dropdown (combobox) using Popover + Command.
 * Use for column, operator, and value droplists in filters and elsewhere.
 */

import {
  useEffect,
  useMemo,
  useRef,
  useState,
  type ComponentType,
  type ReactNode,
} from 'react'
import { ChevronDown, Loader2 } from 'lucide-react'
import { Button } from '@/components/ui/button'
import {
  Command,
  CommandEmpty,
  CommandGroup,
  CommandInput,
  CommandItem,
  CommandList,
} from '@/components/ui/command'
import {
  Popover,
  PopoverContent,
  PopoverTrigger,
} from '@/components/ui/popover'
import { useModalAwarePopover } from '@/lib/layout/modal-portal-host'
import { cn } from '@/lib/utils'
import { useT } from '@/lib/i18n/translate'

export interface SearchableSelectItem {
  value: string
  label: string
  /** Extra text included in filter matching (defaults to label). */
  searchText?: string
  /** Secondary line shown in the dropdown list. */
  description?: string
  /** When true, description is shown on the same line as the label. */
  inlineDescription?: boolean
  /**
   * Optional leading icon in the trigger and list: a Lucide icon, or any mark
   * that takes a class, such as a Git provider's.
   */
  icon?: ComponentType<{ className?: string }>
  /** Trailing mark in the list and the trigger, such as a status badge. */
  badge?: ReactNode
  /** Heading of the section the item is listed under; items keep their order within it. */
  group?: string
}

export interface SearchableSelectProps {
  value: string
  onValueChange: (value: string) => void
  items: SearchableSelectItem[]
  /** Pinned below the scrollable list with a separator; not affected by search filtering. */
  footerItems?: SearchableSelectItem[]
  placeholder?: string
  searchPlaceholder?: string
  disabled?: boolean
  triggerClassName?: string
  contentClassName?: string
  /**
   * Overrides the scroll area's sizing. The default reserves `min-h-[180px]` so
   * droplists with many options do not resize while searching; pass `min-h-0`
   * where the list is short and that reservation reads as empty space.
   */
  listClassName?: string
  emptyMessage?: string
  /** When true, trigger shows placeholder-style text when no value selected */
  showPlaceholderWhenEmpty?: boolean
  /** When set, search is handled externally and cmdk filtering is disabled. */
  onSearchChange?: (query: string) => void
  /** Show a spinner in the search field while results are loading. */
  isFetching?: boolean
  hasNextPage?: boolean
  isFetchingNextPage?: boolean
  onLoadMore?: () => void
  /** Optional footer below the list (e.g. "Showing X of Y"). */
  listFooter?: ReactNode
  /** Called when the popover opens or closes. */
  onOpenChange?: (open: boolean) => void
  /** Applied to the trigger button (e.g. for label `htmlFor`). */
  id?: string
  /** Accessible name for the trigger when no visible label points at it. */
  ariaLabel?: string
  /** Trigger label when `value` is not in the loaded `items` (paged lists). */
  selectedName?: string
}

function focusSearchableSelectInput(content: HTMLElement) {
  requestAnimationFrame(() => {
    content
      .querySelector<HTMLInputElement>('[data-slot="command-input"]')
      ?.focus({ preventScroll: true })
  })
}

/** cmdk listens on the command root; do not stop these keys on the input. */
function isCommandListNavigationKey(key: string) {
  return (
    key === 'ArrowDown' ||
    key === 'ArrowUp' ||
    key === 'Home' ||
    key === 'End' ||
    key === 'Enter' ||
    key === 'Escape'
  )
}

function SearchableSelectItemContent({ item }: { item: SearchableSelectItem }) {
  const ItemIcon = item.icon

  if (!item.description && !ItemIcon && !item.badge) {
    return <>{item.label}</>
  }

  if (item.inlineDescription) {
    return (
      <div className="flex min-w-0 items-center gap-2">
        {ItemIcon ? (
          <ItemIcon className="h-3.5 w-3.5 shrink-0 text-muted-foreground" />
        ) : null}
        <span className="flex min-w-0 flex-1 items-center gap-1.5">
          <span className="truncate">{item.label}</span>
          {item.description ? (
            <span className="shrink-0 text-[11px] text-muted-foreground">
              {item.description}
            </span>
          ) : null}
        </span>
        {item.badge ? <span className="shrink-0">{item.badge}</span> : null}
      </div>
    )
  }

  return (
    <div className="flex min-w-0 flex-1 items-start gap-2">
      {ItemIcon ? (
        <ItemIcon className="mt-0.5 h-3.5 w-3.5 shrink-0 text-muted-foreground" />
      ) : null}
      <div className="flex min-w-0 flex-1 flex-col gap-0.5">
        <span className="truncate">{item.label}</span>
        {item.description ? (
          <span className="truncate text-[11px] text-muted-foreground">
            {item.description}
          </span>
        ) : null}
      </div>
      {item.badge ? (
        <span className="shrink-0 self-center">{item.badge}</span>
      ) : null}
    </div>
  )
}

/** Items split into their sections, in the order each section first appears. */
function groupItems(
  items: SearchableSelectItem[],
): [string | undefined, SearchableSelectItem[]][] {
  const groups = new Map<string | undefined, SearchableSelectItem[]>()
  for (const item of items) {
    const group = groups.get(item.group)
    if (group) group.push(item)
    else groups.set(item.group, [item])
  }
  return [...groups]
}

export function SearchableSelect({
  value,
  onValueChange,
  items,
  footerItems,
  placeholder = 'Select…',
  searchPlaceholder = 'Search...',
  disabled = false,
  triggerClassName,
  contentClassName,
  listClassName,
  emptyMessage = 'No results',
  showPlaceholderWhenEmpty = true,
  onSearchChange,
  isFetching = false,
  hasNextPage = false,
  isFetchingNextPage = false,
  onLoadMore,
  listFooter,
  onOpenChange,
  id,
  ariaLabel,
  selectedName,
}: SearchableSelectProps) {
  const t = useT()
  const [open, setOpen] = useState(false)
  const { rootRef, portalContainer, modal, handleOpenChange } =
    useModalAwarePopover()
  const listScrollRef = useRef<HTMLDivElement>(null)
  const sentinelRef = useRef<HTMLDivElement>(null)
  const allItems = useMemo(
    () => [...items, ...(footerItems ?? [])],
    [items, footerItems],
  )
  const selectedItem = allItems.find((i) => i.value === value)
  const selectedLabel = selectedItem?.label ?? selectedName ?? ''
  const displayText =
    value && selectedLabel
      ? selectedLabel
      : showPlaceholderWhenEmpty
        ? placeholder
        : ''
  const SelectedIcon = selectedItem?.icon

  useEffect(() => {
    const sentinel = sentinelRef.current
    const root = listScrollRef.current
    if (!sentinel || !root || !open || !hasNextPage || isFetchingNextPage || !onLoadMore) {
      return
    }

    const observer = new IntersectionObserver(
      (entries) => {
        const [entry] = entries
        if (entry.isIntersecting && hasNextPage && !isFetchingNextPage) {
          onLoadMore()
        }
      },
      { root, rootMargin: '120px', threshold: 0.1 },
    )

    observer.observe(sentinel)
    return () => observer.disconnect()
  }, [hasNextPage, isFetchingNextPage, onLoadMore, open, items.length])

  return (
    <div ref={rootRef} className="contents">
    <Popover
      open={open}
      modal={modal}
      onOpenChange={(nextOpen) => {
        handleOpenChange(nextOpen)
        setOpen(nextOpen)
        onOpenChange?.(nextOpen)
        if (!nextOpen && onSearchChange) {
          onSearchChange('')
        }
      }}
    >
      <PopoverTrigger asChild>
        <Button
          id={id}
          type="button"
          variant="outline"
          role="combobox"
          aria-label={ariaLabel}
          aria-expanded={open}
          disabled={disabled}
          className={cn(
            'h-9 w-full justify-between gap-2 text-[13px] font-normal',
            !value && showPlaceholderWhenEmpty && 'text-muted-foreground',
            triggerClassName,
          )}
        >
          <span className="flex min-w-0 items-center gap-2 truncate">
            {SelectedIcon ? (
              <SelectedIcon className="h-3.5 w-3.5 shrink-0 text-muted-foreground" />
            ) : null}
            <span className="flex min-w-0 items-center gap-1.5 truncate">
              <span className="truncate">{t(displayText || placeholder)}</span>
              {selectedItem?.inlineDescription && selectedItem.description ? (
                <span className="shrink-0 text-[11px] text-muted-foreground">
                  {selectedItem.description}
                </span>
              ) : null}
              {selectedItem?.badge ? (
                <span className="shrink-0">{selectedItem.badge}</span>
              ) : null}
            </span>
          </span>
          <ChevronDown className="h-4 w-4 shrink-0 opacity-50" />
        </Button>
      </PopoverTrigger>
      <PopoverContent
        container={portalContainer}
        className={cn(
          'max-h-[min(320px,var(--radix-popover-content-available-height))] w-[var(--radix-popover-trigger-width)] overflow-hidden p-0',
          contentClassName,
        )}
        align="start"
        onWheelCapture={(event) => {
          event.stopPropagation()
        }}
        onCloseAutoFocus={(event) => {
          if (portalContainer) event.preventDefault()
        }}
        onOpenAutoFocus={(event) => {
          event.preventDefault()
          focusSearchableSelectInput(event.currentTarget as HTMLElement)
        }}
        onEscapeKeyDown={(event) => {
          // Dialog listens on document capture; close the list without closing the modal.
          event.stopPropagation()
        }}
        onKeyDown={(event) => {
          if (event.key === 'Tab') return
          // Keep parent modal focus traps and scroll containers from handling list keys.
          event.stopPropagation()
        }}
      >
        <Command
          shouldFilter={!onSearchChange}
          loop
          className="overflow-hidden"
        >
          <div className="relative">
            <CommandInput
              placeholder={t(searchPlaceholder)}
              className={cn('h-9 text-[13px]', isFetching && 'pe-8')}
              onValueChange={onSearchChange}
              onKeyDown={(event) => {
                if (isCommandListNavigationKey(event.key)) return
                event.stopPropagation()
              }}
            />
            <div
              className={cn(
                'pointer-events-none absolute end-3 top-1/2 -translate-y-1/2 transition-opacity duration-200',
                isFetching ? 'opacity-100' : 'opacity-0',
              )}
              aria-hidden
            >
              <Loader2 className="h-4 w-4 animate-spin text-muted-foreground" />
            </div>
          </div>
          <CommandList
            ref={listScrollRef}
            className={cn(
              'min-h-[180px] max-h-[240px] overflow-y-auto overscroll-contain',
              listClassName,
            )}
          >
            {items.length === 0 && isFetching ? (
              <div className="px-3 py-6 text-center text-[12px] text-muted-foreground">
                {t('Loading…')}
              </div>
            ) : items.length === 0 && !(footerItems?.length) ? (
              <CommandEmpty className="py-4 text-center text-[13px] text-muted-foreground">
                {t(emptyMessage)}
              </CommandEmpty>
            ) : (
              groupItems(items).map(([heading, groupedItems], index, groups) => (
              <CommandGroup key={heading ?? ''} heading={heading ? t(heading) : undefined}>
                {groupedItems.map((item) => (
                  <CommandItem
                    key={item.value}
                    value={`${item.value} ${item.searchText ?? item.label}`}
                    className="text-[13px]"
                    onSelect={() => {
                      onValueChange(item.value)
                      setOpen(false)
                      onSearchChange?.('')
                    }}
                  >
                    <SearchableSelectItemContent item={item} />
                  </CommandItem>
                ))}
                {index === groups.length - 1 && hasNextPage ? (
                  <div ref={sentinelRef} className="h-px w-full shrink-0" aria-hidden />
                ) : null}
                {index === groups.length - 1 && isFetchingNextPage ? (
                  <div className="flex items-center justify-center py-2">
                    <Loader2 className="h-3.5 w-3.5 animate-spin text-muted-foreground" />
                  </div>
                ) : null}
              </CommandGroup>
              ))
            )}
          </CommandList>
          {footerItems && footerItems.length > 0 ? (
            <div className="shrink-0 border-t border-border bg-popover p-1">
              {footerItems.map((item) => (
                <button
                  key={item.value}
                  type="button"
                  className="relative flex w-full cursor-pointer items-center gap-2 rounded-sm px-2 py-1.5 text-start text-[13px] outline-hidden hover:bg-accent hover:text-accent-foreground"
                  onClick={() => {
                    onValueChange(item.value)
                    setOpen(false)
                    onSearchChange?.('')
                  }}
                >
                  <SearchableSelectItemContent item={item} />
                </button>
              ))}
            </div>
          ) : null}
          {listFooter ? (
            <div className="border-t border-border px-3 py-2 text-[11px] tabular-nums text-muted-foreground">
              {listFooter}
            </div>
          ) : null}
        </Command>
      </PopoverContent>
    </Popover>
    </div>
  )
}

import { useMemo, useState } from 'react'
import { Check, ChevronDown } from 'lucide-react'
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
import {
  findMongoCollationLocale,
  MONGO_COLLATION_LOCALES,
  mongoCollationLanguageName,
} from '@/lib/mongo/collation'
import { useI18n } from '@/lib/i18n'
import { useModalAwarePopover } from '@/lib/layout/modal-portal-host'
import { useT } from '@/lib/i18n/translate'
import { cn } from '@/lib/utils'

type MongoCollationLocalePickerProps = {
  id?: string
  /** A locale code, or empty for binary comparison (`simple`). */
  value: string
  onChange: (value: string) => void
  disabled?: boolean
  className?: string
}

/** Searchable list of the collation locales MongoDB accepts. */
export function MongoCollationLocalePicker({
  id,
  value,
  onChange,
  disabled = false,
  className,
}: MongoCollationLocalePickerProps) {
  const t = useT()
  const { language } = useI18n()
  const [open, setOpen] = useState(false)
  // Inside a dialog the list renders in the dialog, so its search box can
  // take focus from the dialog's focus trap.
  const { rootRef, portalContainer, modal, handleOpenChange } =
    useModalAwarePopover()

  const options = useMemo(
    () =>
      MONGO_COLLATION_LOCALES.map((locale) => {
        const name = mongoCollationLanguageName(locale, language)
        return {
          ...locale,
          name,
          search: [locale.code, locale.language, name, locale.variant]
            .filter(Boolean)
            .join(' '),
        }
      }),
    [language],
  )

  const selected = value ? findMongoCollationLocale(value) : undefined
  const noneLabel = t('None (binary comparison)')

  const choose = (next: string) => {
    onChange(next)
    handleOpenChange(false)
    setOpen(false)
  }

  return (
    // A block wrapper, not `contents`: the form's `space-y-*` spacing
    // applies to this element, and a `contents` box has no margin.
    <div ref={rootRef}>
      <Popover
        open={open}
        modal={modal}
        onOpenChange={(nextOpen) => {
          handleOpenChange(nextOpen)
          setOpen(nextOpen)
        }}
      >
        <PopoverTrigger asChild>
          <Button
            id={id}
            type="button"
            variant="outline"
            role="combobox"
            aria-expanded={open}
            disabled={disabled}
            className={cn(
              'h-9 w-full justify-between gap-2 text-[13px] font-normal',
              className,
            )}
          >
            <span className="flex min-w-0 flex-1 items-baseline justify-between gap-2">
              {value ? (
                <>
                  <span className="truncate">
                    {selected
                      ? mongoCollationLanguageName(selected, language)
                      : value}
                    {selected?.variant ? (
                      <span className="text-muted-foreground">
                        {' '}
                        · {selected.variant}
                      </span>
                    ) : null}
                  </span>
                  {selected ? (
                    <span
                      dir="ltr"
                      className="shrink-0 font-mono text-[12px] text-muted-foreground"
                    >
                      {value}
                    </span>
                  ) : null}
                </>
              ) : (
                <span className="truncate text-muted-foreground">
                  {noneLabel}
                </span>
              )}
            </span>
            <ChevronDown className="h-4 w-4 shrink-0 opacity-50" />
          </Button>
        </PopoverTrigger>
        <PopoverContent
          container={portalContainer}
          onCloseAutoFocus={(event) => {
            if (portalContainer) event.preventDefault()
          }}
          className="max-h-[min(360px,var(--radix-popover-content-available-height))] w-[var(--radix-popover-trigger-width)] min-w-[280px] overflow-hidden p-0"
          align="start"
          onWheelCapture={(event) => {
            event.stopPropagation()
          }}
        >
          <Command>
            <CommandInput
              placeholder={t('Search locales...')}
              className="h-9 text-[13px]"
            />
            <CommandList className="max-h-[280px] overflow-y-auto overscroll-contain p-1">
              <CommandEmpty className="py-4 text-center text-[13px] text-muted-foreground">
                {t('No locales found')}
              </CommandEmpty>
              <CommandGroup>
                <CommandItem
                  value={`simple ${noneLabel}`}
                  className="rounded-md px-2 py-2 text-[13px] aria-selected:bg-accent"
                  onSelect={() => choose('')}
                >
                  <Check
                    className={cn(
                      'me-2 h-4 w-4 shrink-0',
                      value ? 'opacity-0' : 'opacity-100',
                    )}
                  />
                  <span className="flex-1 truncate">{noneLabel}</span>
                  <span
                    dir="ltr"
                    className="ms-3 shrink-0 font-mono text-[12px] text-muted-foreground"
                  >
                    simple
                  </span>
                </CommandItem>
                {options.map((option) => (
                  <CommandItem
                    key={option.code}
                    value={option.search}
                    className="rounded-md px-2 py-2 text-[13px] aria-selected:bg-accent"
                    onSelect={() => choose(option.code)}
                  >
                    <Check
                      className={cn(
                        'me-2 h-4 w-4 shrink-0',
                        value === option.code ? 'opacity-100' : 'opacity-0',
                      )}
                    />
                    <span className="flex-1 truncate">
                      {option.name}
                      {option.variant ? (
                        <span className="text-muted-foreground">
                          {' '}
                          · {option.variant}
                        </span>
                      ) : null}
                    </span>
                    <span
                      dir="ltr"
                      className="ms-3 shrink-0 font-mono text-[12px] text-muted-foreground"
                    >
                      {option.code}
                    </span>
                  </CommandItem>
                ))}
              </CommandGroup>
            </CommandList>
          </Command>
        </PopoverContent>
      </Popover>
    </div>
  )
}

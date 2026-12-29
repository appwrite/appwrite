import { useMemo, useState } from 'react'
import { Check, ChevronDown } from 'lucide-react'
import { Button } from '@/components/ui/button'
import { ColumnArrayCheckbox } from '@/components/pages/projects/$projectId/databases/_components/ColumnArrayCheckbox'
import {
  Command,
  CommandEmpty,
  CommandGroup,
  CommandInput,
  CommandItem,
  CommandList,
} from '@/components/ui/command'
import { Input } from '@/components/ui/input'
import { Label } from '@/components/ui/label'
import {
  Popover,
  PopoverContent,
  PopoverTrigger,
} from '@/components/ui/popover'
import { useModalAwarePopover } from '@/lib/layout/modal-portal-host'
import {
  createDefaultPostgresColumnTypeState,
  formatPostgresColumnTypeLabel,
  formatPostgresColumnTypePropertyLimits,
  getPostgresColumnTypeDefinition,
  getPostgresColumnTypePropertyPlaceholder,
  getPostgresColumnTypePropertyRangeError,
  getPostgresColumnTypePropertyValue,
  getPostgresColumnTypeSearchValue,
  isPostgresSerialColumnType,
  POSTGRES_COLUMN_TYPE_DEFINITIONS,
  POSTGRES_COLUMN_TYPE_GROUPS,
  type PostgresColumnTypeId,
  type PostgresColumnTypeProperty,
  type PostgresColumnTypeState,
} from '@/lib/postgres-column-types'
import { cn } from '@/lib/utils'
import { useT } from '@/lib/i18n/translate'

type PostgresColumnTypeSelectorProps = {
  value: PostgresColumnTypeState
  onChange: (value: PostgresColumnTypeState) => void
  allowSerialTypes?: boolean
  /** Compact trigger for inline column grids (hides label and advanced options). */
  compact?: boolean
  /** Show length/precision fields. Defaults to the inverse of `compact`. */
  showTypeOptions?: boolean
  /** Show the array checkbox. Defaults to the inverse of `compact`. */
  showArrayOption?: boolean
  /** Show the type picker trigger. Defaults to true. */
  showTypePicker?: boolean
}

function PostgresColumnTypePropertyField({
  property,
  value,
  onChange,
}: {
  property: PostgresColumnTypeProperty
  value: PostgresColumnTypeState
  onChange: (value: PostgresColumnTypeState) => void
}) {
  const t = useT()
  const propertyValue = getPostgresColumnTypePropertyValue(value, property.key)
  const inputId = `postgres-column-${property.key}`
  const limitsLabel = formatPostgresColumnTypePropertyLimits(property)
  const rangeError = getPostgresColumnTypePropertyRangeError(
    property,
    propertyValue,
  )

  const handleChange = (nextValue: number | undefined) => {
    onChange({
      ...value,
      [property.key]: nextValue,
    })
  }

  return (
    <div className="space-y-2">
      <div className="flex items-start justify-between gap-3">
        <Label htmlFor={inputId} className="text-[12px] font-medium leading-snug">
          {t(property.label)}
        </Label>
        <span className="shrink-0 text-end text-[11px] font-medium tabular-nums text-muted-foreground">
          {limitsLabel}
        </span>
      </div>
      {property.hint ? (
        <p className="text-[11px] text-muted-foreground">{t(property.hint)}</p>
      ) : null}
      {property.optional && property.optionalEmptyLabel ? (
        <p className="text-[11px] text-muted-foreground">
          {t('Leave empty for')} {t(property.optionalEmptyLabel)}.
        </p>
      ) : null}
      <Input
        id={inputId}
        type="number"
        min={property.min}
        max={property.max}
        value={propertyValue ?? ''}
        placeholder={(() => {
          const placeholder = getPostgresColumnTypePropertyPlaceholder(property)
          return placeholder ? t(placeholder) : undefined
        })()}
        aria-invalid={rangeError ? true : undefined}
        onChange={(event) => {
          const raw = event.target.value.trim()
          if (!raw) {
            handleChange(undefined)
            return
          }
          const parsed = Number.parseInt(raw, 10)
          handleChange(Number.isFinite(parsed) ? parsed : undefined)
        }}
        className={cn(
          'tabular-nums',
          rangeError && 'border-destructive focus-visible:ring-destructive/30',
        )}
      />
      {rangeError ? (
        <p className="text-[12px] text-destructive">{rangeError}</p>
      ) : null}
    </div>
  )
}

export function PostgresColumnTypeSelector({
  value,
  onChange,
  allowSerialTypes = true,
  compact = false,
  showTypeOptions,
  showArrayOption,
  showTypePicker = true,
}: PostgresColumnTypeSelectorProps) {
  const t = useT()
  const [open, setOpen] = useState(false)
  const { rootRef, portalContainer, modal, handleOpenChange } =
    useModalAwarePopover()
  const definition = getPostgresColumnTypeDefinition(value.typeId)
  const resolvedShowTypeOptions = showTypeOptions ?? !compact
  const resolvedShowArrayOption = showArrayOption ?? !compact

  const visibleDefinitions = useMemo(
    () =>
      POSTGRES_COLUMN_TYPE_DEFINITIONS.filter(
        (entry) => allowSerialTypes || !entry.createOnly,
      ),
    [allowSerialTypes],
  )

  const supportsArray = !isPostgresSerialColumnType(value.typeId)

  const handleTypeChange = (nextTypeId: PostgresColumnTypeId) => {
    const next = createDefaultPostgresColumnTypeState(nextTypeId)
    if (value.isArray && !isPostgresSerialColumnType(nextTypeId)) {
      next.isArray = true
    }
    onChange(next)
  }

  return (
    <div className={compact ? '' : 'space-y-3'}>
      {showTypePicker ? (
        <div ref={rootRef} className={compact ? '' : 'space-y-2'}>
          {!compact ? (
            <Label htmlFor="postgres-column-type" className="text-[12px] font-medium">
              {t('Type')} <span className="text-destructive">*</span>
            </Label>
          ) : null}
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
                id={compact ? undefined : 'postgres-column-type'}
                type="button"
                variant="outline"
                role="combobox"
                aria-expanded={open}
                className={cn(
                  'w-full justify-between gap-2 font-normal',
                  compact
                    ? 'h-8 px-2 text-[12px]'
                    : 'h-9 text-[13px]',
                )}
              >
                <span className="truncate">{formatPostgresColumnTypeLabel(value)}</span>
                <ChevronDown className="h-3.5 w-3.5 shrink-0 opacity-50" />
              </Button>
            </PopoverTrigger>
            <PopoverContent
              container={portalContainer}
              className="max-h-[min(360px,var(--radix-popover-content-available-height))] w-[max(var(--radix-popover-trigger-width),20rem)] overflow-hidden p-0"
              align="start"
              onWheelCapture={(event) => {
                event.stopPropagation()
              }}
              onCloseAutoFocus={(event) => {
                if (portalContainer) event.preventDefault()
              }}
            >
              <Command>
                <CommandInput
                  placeholder={t('Search types...')}
                  className="h-9 text-[13px]"
                  onKeyDown={(event) => event.stopPropagation()}
                />
                <CommandList className="max-h-[280px] overflow-y-auto overscroll-contain">
                  <CommandEmpty className="py-4 text-center text-[13px] text-muted-foreground">
                    {t('No types found')}
                  </CommandEmpty>
                  {POSTGRES_COLUMN_TYPE_GROUPS.map((group) => {
                    const options = visibleDefinitions.filter(
                      (entry) => entry.group === group,
                    )
                    if (options.length === 0) return null

                    return (
                      <CommandGroup
                        key={group}
                        heading={t(group)}
                        className="[&_[cmdk-group-heading]]:text-[11px] [&_[cmdk-group-heading]]:uppercase [&_[cmdk-group-heading]]:tracking-wider"
                      >
                        {options.map((entry) => (
                          <CommandItem
                            key={entry.id}
                            value={getPostgresColumnTypeSearchValue(entry)}
                            className="text-[13px]"
                            onSelect={() => {
                              handleTypeChange(entry.id)
                              setOpen(false)
                            }}
                          >
                            <Check
                              className={cn(
                                'me-2 h-4 w-4 shrink-0',
                                value.typeId === entry.id
                                  ? 'opacity-100'
                                  : 'opacity-0',
                              )}
                            />
                            <div className="flex min-w-0 flex-1 items-baseline justify-between gap-3">
                              <span className="shrink-0">{entry.label}</span>
                              <span className="truncate text-[11px] text-muted-foreground">
                                {t(entry.description)}
                              </span>
                            </div>
                          </CommandItem>
                        ))}
                      </CommandGroup>
                    )
                  })}
                </CommandList>
              </Command>
            </PopoverContent>
          </Popover>
        </div>
      ) : null}

      {resolvedShowArrayOption && supportsArray ? (
        <ColumnArrayCheckbox
          id="postgres-column-array"
          checked={value.isArray === true}
          onCheckedChange={(checked) =>
            onChange({
              ...value,
              isArray: checked,
            })
          }
          variant="detailed"
        />
      ) : null}

      {resolvedShowTypeOptions && definition.properties.length > 0 ? (
        <div className="space-y-3 rounded-lg border border-border bg-muted/20 px-3 py-3">
          <p className="text-[11px] font-semibold uppercase tracking-wider text-muted-foreground">
            {t('Type options')}
          </p>
          {definition.properties.map((property) => (
            <PostgresColumnTypePropertyField
              key={property.key}
              property={property}
              value={value}
              onChange={onChange}
            />
          ))}
        </div>
      ) : null}
    </div>
  )
}

import { useMemo, useState, type ComponentType, type ReactNode } from 'react'
import { useQuery } from '@tanstack/react-query'
import { ArrowLeft, Boxes, Check, ChevronDown, ChevronRight, Hash, Loader2, Receipt, X } from 'lucide-react'
import { Button } from '@/components/ui/button'
import {
  Command,
  CommandGroup,
  CommandInput,
  CommandItem,
  CommandList,
} from '@/components/ui/command'
import { Popover, PopoverContent, PopoverTrigger } from '@/components/ui/popover'
import type { BlockState } from '@/lib/admin/blocks'
import {
  ADMIN_ENTITY_ICONS,
  ADMIN_ENTITY_LABELS,
  organizationEntity,
  projectEntity,
  useAdminEntities,
  userEntity,
  type AdminEntity,
  type AdminEntityKind,
} from '@/lib/admin/entities'
import { RESOURCE_KINDS, resourceKindOf } from '@/lib/admin/resources'
import { useDebouncedValue } from '@/lib/hooks/useDebouncedValue'
import { useModalAwarePopover } from '@/lib/layout/modal-portal-host'
import {
  adminInvoicesQueryOptions,
  adminOrganizationActorsQueryOptions,
  adminOrganizationLookupQueryOptions,
  adminOrganizationProjectQueryOptions,
  adminOrganizationProjectsQueryOptions,
  adminProjectOrganizationQueryOptions,
  adminProjectResourcesQueryOptions,
  adminUserLookupQueryOptions,
  isLookupTerm,
} from '@/lib/react-query/hooks/admin'
import { cn } from '@/lib/utils'
import { BlockedBadge, formatAmount, RESOURCE_ICONS, useAdminNames } from './Cells'

/** How many matches a picker lists; more is a sign to type more. */
const PICKER_LIMIT = 25
/** Recent and pinned entities offered before anything is typed. */
const RECENT_LIMIT = 8

/**
 * `filter`: a compact toolbar control that reads `Label: value`, with an
 * "All" choice. `field`: a full-width form control for action dialogs.
 */
type Variant = 'filter' | 'field'

type Option = {
  key: string
  group: string
  icon: ComponentType<{ className?: string }>
  id: string
  name?: string
  detail?: string
  blocked?: BlockState
  /** Projects: an organization opens into its projects instead of picking. */
  opens?: boolean
  onSelect: () => void
}

const NOUNS: Record<AdminEntityKind, string> = {
  user: 'user',
  organization: 'organization',
  project: 'project',
}

const PLURALS: Record<AdminEntityKind, string> = {
  user: 'users',
  organization: 'organizations',
  project: 'projects',
}

/**
 * A user, organization or project, searched through the Admin APIs: by
 * name, email or ID, with the operator's pinned and recent ones first. The
 * Admin API lists projects per organization only, so without
 * `organizationId` a project is found by opening its organization, or by
 * pasting its ID.
 */
export function EntitySelector({
  kind,
  value,
  onChange,
  organizationId,
  variant = 'field',
  label = ADMIN_ENTITY_LABELS[kind],
  emptyLabel,
  id,
  className,
}: {
  kind: AdminEntityKind
  value: string | undefined
  /** The picked entity, or undefined for "All" (filters). */
  onChange: (entity: AdminEntity | undefined) => void
  /** Projects: list this organization's projects only. */
  organizationId?: string
  variant?: Variant
  label?: string
  /** Offered first to pick none; filters default to "All". */
  emptyLabel?: string
  id?: string
  className?: string
}) {
  const [open, setOpen] = useState(false)
  const [term, setTerm] = useState('')
  const debounced = useDebouncedValue(term.trim(), 200)
  const [picked, setPicked] = useState<AdminEntity | null>(null)
  const none = emptyLabel ?? (variant === 'filter' ? `All ${PLURALS[kind]}` : undefined)
  // Projects: the organization being browsed, when none is fixed.
  const [browsing, setBrowsing] = useState<{ id: string; name?: string } | null>(null)
  const scope = kind === 'project' ? (organizationId ?? browsing?.id) : undefined
  const { recent, pinned } = useAdminEntities()

  const known = useMemo(
    () =>
      value
        ? [picked, ...pinned, ...recent].find(
            (entity): entity is AdminEntity => !!entity && entity.kind === kind && entity.id === value,
          )
        : undefined,
    [kind, value, picked, pinned, recent],
  )
  const owner = useQuery({
    ...adminProjectOrganizationQueryOptions(value ?? ''),
    enabled: kind === 'project' && !!value && !organizationId && !known?.organizationId,
  })
  const valueOrganization = organizationId ?? known?.organizationId ?? owner.data ?? undefined
  const names = useAdminNames({
    users: kind === 'user' ? [value] : [],
    organizations: kind === 'organization' ? [value] : scope ? [scope] : [],
    projects: kind === 'project' ? [{ organizationId: valueOrganization, projectId: value }] : [],
  })

  const users = useQuery({
    ...adminUserLookupQueryOptions(debounced),
    enabled: open && kind === 'user' && debounced.length > 1,
  })
  const organizations = useQuery({
    ...adminOrganizationLookupQueryOptions(debounced),
    enabled: open && debounced.length > 0 && (kind === 'organization' || (kind === 'project' && !scope)),
  })
  const projects = useQuery({
    ...adminOrganizationProjectsQueryOptions(scope ?? '', debounced, { page: 1, limit: PICKER_LIMIT }),
    enabled: open && !!scope,
  })
  const fetching = users.isFetching || organizations.isFetching || projects.isFetching

  const close = () => {
    setOpen(false)
    setTerm('')
  }
  const pick = (entity: AdminEntity | undefined) => {
    setPicked(entity ?? null)
    onChange(entity)
    close()
  }
  const entityOption = (group: string, entity: AdminEntity): Option => ({
    key: `${group}:${entity.kind}:${entity.id}`,
    group,
    icon: ADMIN_ENTITY_ICONS[entity.kind],
    id: entity.id,
    name: entity.name,
    detail: entity.detail,
    blocked: entity.blocked,
    onSelect: () => pick(entity),
  })

  const options = ((): Option[] => {
    const list: Option[] = []
    const seen = new Set<string>()
    const push = (option: Option) => {
      const key = `${option.opens ? 'open' : 'pick'}:${option.id}`
      if (seen.has(key)) return
      seen.add(key)
      list.push(option)
    }
    const needle = debounced.toLowerCase()
    const remembered = [...pinned, ...recent].filter(
      (entity) =>
        entity.kind === kind &&
        (!scope || entity.organizationId === scope) &&
        (!needle ||
          entity.id.toLowerCase().includes(needle) ||
          !!entity.name?.toLowerCase().includes(needle)),
    )

    if (kind === 'project' && scope) {
      for (const project of projects.data?.items ?? []) {
        push(entityOption('Projects', projectEntity(project)))
      }
    } else {
      remembered.slice(0, RECENT_LIMIT).forEach((entity) => push(entityOption('Recent', entity)))
      if (kind === 'user') {
        for (const user of users.data ?? []) push(entityOption('Users', userEntity(user)))
      } else if (kind === 'organization') {
        for (const org of organizations.data ?? []) {
          push(entityOption('Organizations', organizationEntity(org)))
        }
      } else if (needle) {
        for (const org of organizations.data ?? []) {
          const entity = organizationEntity(org)
          push({
            ...entityOption('Find in an organization', entity),
            key: `open:${org.$id}`,
            opens: true,
            onSelect: () => {
              setBrowsing({ id: org.$id, name: org.name || undefined })
              setTerm('')
            },
          })
        }
      }
    }
    // Anything ID-shaped can be used as typed: a deleted organization's
    // invoices, or a project whose organization is unknown.
    if (isLookupTerm(debounced) && !list.some((option) => !option.opens && option.id === debounced)) {
      push({
        key: `id:${debounced}`,
        group: 'ID',
        icon: Hash,
        id: debounced,
        name: `Use ${NOUNS[kind]} ID`,
        onSelect: () => pick({ kind, id: debounced, organizationId: scope }),
      })
    }
    return list
  })()

  const current = value
    ? {
        name: names[kind](value) ?? known?.name,
        blocked: names.blocked[kind](value),
      }
    : undefined
  const Icon = ADMIN_ENTITY_ICONS[kind]
  const searchPlaceholder =
    kind === 'user'
      ? 'Name, email or user ID'
      : kind === 'organization'
        ? 'Name or organization ID'
        : scope
          ? 'Project name or ID'
          : 'Organization name, or a project ID'
  const empty = !debounced
    ? kind === 'project' && !scope
      ? 'Search organizations to list their projects, or paste a project ID.'
      : `Type to search ${PLURALS[kind]}.`
    : kind === 'user' && debounced.length < 2
      ? 'Type one more character.'
      : `No ${NOUNS[kind]} matches “${debounced}”.`

  return (
    <PickerShell
      open={open}
      onOpenChange={(next) => {
        if (next) {
          // Reopen a picked project among its organization's projects.
          const org = kind === 'project' && !organizationId ? valueOrganization : undefined
          setBrowsing(org ? { id: org, name: names.organization(org) } : null)
        } else {
          setTerm('')
        }
        setOpen(next)
      }}
      variant={variant}
      label={label}
      id={id}
      className={className}
      trigger={
        current ? (
          <SelectedValue icon={Icon} name={current.name} id={value!} blocked={current.blocked} variant={variant} />
        ) : null
      }
      placeholder={variant === 'filter' ? 'All' : (emptyLabel ?? `Select ${NOUNS[kind]}`)}
      term={term}
      onTermChange={setTerm}
      searchPlaceholder={searchPlaceholder}
      fetching={fetching}
      onBackspaceEmpty={browsing && !organizationId ? () => setBrowsing(null) : undefined}
      header={
        kind === 'project' && scope ? (
          <div className="flex items-center gap-2 border-b border-border px-2 py-1.5 text-[12px] text-muted-foreground">
            {organizationId ? null : (
              <button
                type="button"
                onClick={() => setBrowsing(null)}
                className="flex cursor-pointer items-center gap-1 rounded px-1 py-0.5 hover:bg-accent hover:text-foreground"
              >
                <ArrowLeft className="size-3.5" />
                Organizations
              </button>
            )}
            <span className="min-w-0 truncate">
              Projects in{' '}
              <span className="text-foreground">{browsing?.name ?? names.organization(scope) ?? scope}</span>
            </span>
          </div>
        ) : null
      }
      clear={none && value ? { label: none, onSelect: () => pick(undefined) } : undefined}
      options={options}
      selected={value}
      empty={empty}
    />
  )
}

/**
 * One resource of a project, such as a site or a bucket, listed through the
 * project's SDK as its organization's owner (`sdk.forProjectAs`), the way the
 * project's Resources section lists them. Types it cannot list (a file needs
 * its bucket) take a typed ID.
 */
export function ResourceSelector({
  projectId,
  organizationId,
  type,
  value,
  onChange,
  variant = 'field',
  emptyLabel,
  id,
  className,
}: {
  projectId: string
  /** The project's organization; looked up from its threats when missing. */
  organizationId?: string
  /** A block or threat resource type, such as `sites`. */
  type: string
  value: string | undefined
  onChange: (resourceId: string | undefined) => void
  variant?: Variant
  /** Offered first to pick none: "All" in filters, "Every site" in a block. */
  emptyLabel?: string
  id?: string
  className?: string
}) {
  const [open, setOpen] = useState(false)
  const [term, setTerm] = useState('')
  const debounced = useDebouncedValue(term.trim(), 200)
  const [picked, setPicked] = useState<{ id: string; name: string } | null>(null)
  const kind = resourceKindOf(type)
  const config = kind ? RESOURCE_KINDS[kind] : undefined
  const noun = config?.noun ?? 'resource'
  const Noun = noun.charAt(0).toUpperCase() + noun.slice(1)
  const ResourceIcon = (kind && RESOURCE_ICONS[kind]) || Boxes

  const lookup = useQuery({
    ...adminProjectOrganizationQueryOptions(projectId),
    enabled: open && !!projectId && !organizationId,
  })
  const org = organizationId ?? lookup.data ?? undefined
  const project = useQuery({
    ...adminOrganizationProjectQueryOptions(org, projectId),
    enabled: open && !!org && !!projectId && !!kind,
  })
  const actors = useQuery({
    ...adminOrganizationActorsQueryOptions(org ?? ''),
    enabled: open && !!org && !!kind,
  })
  const actorId = actors.data?.[0]?.userId
  const resources = useQuery({
    ...adminProjectResourcesQueryOptions({
      projectId,
      region: project.data?.region,
      actorId,
      kind: kind ?? 'sites',
      search: debounced,
      paging: { page: 1, limit: PICKER_LIMIT },
    }),
    enabled: open && !!kind && !!actorId && !!project.data,
  })
  const fetching = lookup.isFetching || project.isFetching || actors.isFetching || resources.isFetching

  const close = () => {
    setOpen(false)
    setTerm('')
  }
  const pick = (next: { id: string; name: string } | undefined) => {
    setPicked(next ?? null)
    onChange(next?.id)
    close()
  }

  const options: Option[] = (resources.data?.items ?? []).map((row) => ({
    key: row.$id,
    group: config?.label ?? 'Resources',
    icon: ResourceIcon,
    id: row.$id,
    name: row.name || undefined,
    detail: row.detail,
    onSelect: () => pick({ id: row.$id, name: row.name }),
  }))
  if (isLookupTerm(debounced) && !options.some((option) => option.id === debounced)) {
    options.push({
      key: `id:${debounced}`,
      group: 'ID',
      icon: Hash,
      id: debounced,
      name: `Use ${noun} ID`,
      onSelect: () => pick({ id: debounced, name: '' }),
    })
  }

  const unreachable = !projectId
    ? 'Pick the project first.'
    : !kind
    ? `Paste the ${noun} ID.`
    : open && !fetching && (!org || !actorId)
      ? `Cannot list this project's ${config!.label.toLowerCase()}: ${
          !org ? 'its organization is unknown' : 'its organization has no members'
        }. Paste the ID.`
      : undefined
  const name = picked && picked.id === value ? picked.name : undefined

  return (
    <PickerShell
      open={open}
      onOpenChange={(next) => {
        if (!next) setTerm('')
        setOpen(next)
      }}
      variant={variant}
      label={Noun}
      id={id}
      className={className}
      trigger={value ? <SelectedValue icon={ResourceIcon} name={name || undefined} id={value} variant={variant} /> : null}
      placeholder={emptyLabel ?? (variant === 'filter' ? 'All' : `Select ${noun}`)}
      term={term}
      onTermChange={setTerm}
      searchPlaceholder={kind ? `${Noun} name or ID` : `${Noun} ID`}
      fetching={fetching}
      clear={emptyLabel && value ? { label: emptyLabel, onSelect: () => pick(undefined) } : undefined}
      options={options}
      selected={value}
      empty={
        unreachable ??
        (debounced ? `No ${noun} matches “${debounced}”.` : `This project has no ${config?.label.toLowerCase()}.`)
      }
    />
  )
}

/**
 * An invoice of an organization, by amount and period: the organization's
 * latest invoices, matched on what is typed. Without an organization it
 * takes a typed ID.
 */
export function InvoiceSelector({
  organizationId,
  value,
  onChange,
  variant = 'filter',
  id,
  className,
}: {
  organizationId: string | undefined
  value: string | undefined
  onChange: (invoiceId: string | undefined) => void
  variant?: Variant
  id?: string
  className?: string
}) {
  const [open, setOpen] = useState(false)
  const [term, setTerm] = useState('')
  const debounced = useDebouncedValue(term.trim(), 200)
  const invoices = useQuery({
    ...adminInvoicesQueryOptions({ teamId: organizationId }, { page: 1, limit: PICKER_LIMIT }),
    enabled: open && !!organizationId,
  })

  const close = () => {
    setOpen(false)
    setTerm('')
  }
  const pick = (invoiceId: string | undefined) => {
    onChange(invoiceId)
    close()
  }
  const needle = debounced.toLowerCase()
  const options: Option[] = (invoices.data?.items ?? [])
    .map((invoice) => ({
      invoice,
      text: `${invoice.$id} ${invoice.status} ${formatAmount(invoice.grossAmount, invoice.currency)}`.toLowerCase(),
    }))
    .filter(({ text }) => !needle || text.includes(needle))
    .map(({ invoice }) => ({
      key: invoice.$id,
      group: 'Latest invoices',
      icon: Receipt,
      id: invoice.$id,
      name: `${formatAmount(invoice.grossAmount, invoice.currency)} · ${invoice.status}`,
      detail: invoicePeriod(invoice.from, invoice.to),
      onSelect: () => pick(invoice.$id),
    }))
  if (isLookupTerm(debounced) && !options.some((option) => option.id === debounced)) {
    options.push({
      key: `id:${debounced}`,
      group: 'ID',
      icon: Hash,
      id: debounced,
      name: 'Use invoice ID',
      onSelect: () => pick(debounced),
    })
  }
  const shown = invoices.data?.items.find((invoice) => invoice.$id === value)

  return (
    <PickerShell
      open={open}
      onOpenChange={(next) => {
        if (!next) setTerm('')
        setOpen(next)
      }}
      variant={variant}
      label="Invoice"
      id={id}
      className={className}
      trigger={
        value ? (
          <SelectedValue
            icon={Receipt}
            name={shown ? formatAmount(shown.grossAmount, shown.currency) : undefined}
            id={value}
            variant={variant}
          />
        ) : null
      }
      placeholder={variant === 'filter' ? 'All' : 'Select invoice'}
      term={term}
      onTermChange={setTerm}
      searchPlaceholder={organizationId ? 'Invoice ID, amount or status' : 'Invoice ID'}
      fetching={invoices.isFetching}
      clear={variant === 'filter' && value ? { label: 'All invoices', onSelect: () => pick(undefined) } : undefined}
      options={options}
      selected={value}
      empty={
        !organizationId
          ? 'Pick an organization to list its invoices, or paste an invoice ID.'
          : debounced
            ? `No recent invoice matches “${debounced}”.`
            : 'This organization has no invoices.'
      }
    />
  )
}

function invoicePeriod(from: string, to: string) {
  const format = (value: string) =>
    new Date(value).toLocaleDateString(undefined, { month: 'short', day: 'numeric', year: 'numeric' })
  return `${format(from)} – ${format(to)}`
}

/** The picked value on the trigger: its name over its ID, or the ID. */
function SelectedValue({
  icon: Icon,
  name,
  id,
  blocked,
  variant,
}: {
  icon: ComponentType<{ className?: string }>
  name: string | undefined
  id: string
  blocked?: BlockState
  variant: Variant
}) {
  if (variant === 'filter') {
    return (
      <span className="flex min-w-0 items-center gap-1.5">
        <span className={cn('truncate', !name && 'font-mono text-[12px]')}>{name ?? id}</span>
        <BlockedBadge state={blocked} compact />
      </span>
    )
  }
  return (
    <span className="flex min-w-0 items-center gap-2">
      <Icon className="size-3.5 shrink-0 text-muted-foreground" />
      {name ? <span className="truncate text-foreground">{name}</span> : null}
      <span className="truncate font-mono text-[12px] text-muted-foreground">{id}</span>
      <BlockedBadge state={blocked} compact />
    </span>
  )
}

/**
 * Popover and list shared by the selectors: the trigger, a search box whose
 * results come from the server, grouped options and an empty message.
 */
function PickerShell({
  open,
  onOpenChange,
  variant,
  label,
  id,
  className,
  trigger,
  placeholder,
  term,
  onTermChange,
  searchPlaceholder,
  fetching,
  onBackspaceEmpty,
  header,
  clear,
  options,
  selected,
  empty,
}: {
  open: boolean
  onOpenChange: (open: boolean) => void
  variant: Variant
  label: string
  id?: string
  className?: string
  trigger: ReactNode
  placeholder: string
  term: string
  onTermChange: (term: string) => void
  searchPlaceholder: string
  fetching: boolean
  onBackspaceEmpty?: () => void
  header?: ReactNode
  clear?: { label: string; onSelect: () => void }
  options: Option[]
  selected: string | undefined
  empty: string
}) {
  const { rootRef, portalContainer, modal, handleOpenChange } = useModalAwarePopover()
  const groups = [...new Set(options.map((option) => option.group))]

  return (
    <div ref={rootRef} className="contents">
      <Popover
        open={open}
        modal={modal}
        onOpenChange={(next) => {
          handleOpenChange(next)
          onOpenChange(next)
        }}
      >
        <PopoverTrigger asChild>
          <Button
            id={id}
            type="button"
            variant="outline"
            role="combobox"
            aria-expanded={open}
            aria-label={variant === 'filter' ? label : undefined}
            className={cn(
              'justify-between gap-2 text-[13px] font-normal',
              variant === 'filter' ? 'h-8 w-auto min-w-[9rem] max-w-[18rem] px-3' : 'h-9 w-full',
              className,
            )}
          >
            <span className="flex min-w-0 items-center gap-2">
              {variant === 'filter' ? <span className="shrink-0 text-muted-foreground">{label}:</span> : null}
              {trigger ?? (
                <span className={cn('truncate', variant === 'field' && 'text-muted-foreground')}>{placeholder}</span>
              )}
            </span>
            <ChevronDown className="size-4 shrink-0 opacity-50" />
          </Button>
        </PopoverTrigger>
        <PopoverContent
          container={portalContainer}
          align="start"
          className={cn(
            'max-h-[min(380px,var(--radix-popover-content-available-height))] overflow-hidden p-0',
            variant === 'filter' ? 'w-[22rem]' : 'w-[var(--radix-popover-trigger-width)] min-w-[20rem]',
          )}
          onWheelCapture={(event) => event.stopPropagation()}
          onOpenAutoFocus={(event) => {
            event.preventDefault()
            const content = event.currentTarget as HTMLElement
            requestAnimationFrame(() =>
              content.querySelector<HTMLInputElement>('[data-slot="command-input"]')?.focus({ preventScroll: true }),
            )
          }}
          onCloseAutoFocus={(event) => {
            if (portalContainer) event.preventDefault()
          }}
          onEscapeKeyDown={(event) => {
            // Close the list, not the dialog it sits in.
            event.stopPropagation()
          }}
          onKeyDown={(event) => {
            if (event.key !== 'Tab') event.stopPropagation()
          }}
        >
          <Command shouldFilter={false} loop className="overflow-hidden">
            <div className="relative">
              <CommandInput
                value={term}
                onValueChange={onTermChange}
                placeholder={searchPlaceholder}
                className={cn('h-9 text-[13px]', fetching && 'pe-8')}
                onKeyDown={(event) => {
                  if (event.key === 'Backspace' && !term && onBackspaceEmpty) onBackspaceEmpty()
                }}
              />
              {fetching ? (
                <Loader2
                  className="pointer-events-none absolute end-3 top-1/2 size-4 -translate-y-1/2 animate-spin text-muted-foreground"
                  aria-hidden
                />
              ) : null}
            </div>
            {header}
            <CommandList className="max-h-[280px] overflow-y-auto overscroll-contain">
              {clear ? (
                <CommandGroup>
                  <CommandItem value="__clear__" onSelect={clear.onSelect} className="gap-2.5 text-[13px]">
                    <X className="size-3.5 shrink-0 text-muted-foreground" />
                    {clear.label}
                  </CommandItem>
                </CommandGroup>
              ) : null}
              {options.length === 0 ? (
                <p className="px-3 py-4 text-center text-[13px] text-muted-foreground">
                  {fetching ? 'Searching' : empty}
                </p>
              ) : (
                groups.map((group) => (
                  <CommandGroup key={group} heading={group}>
                    {options
                      .filter((option) => option.group === group)
                      .map((option) => (
                        <CommandItem
                          key={option.key}
                          value={option.key}
                          onSelect={option.onSelect}
                          className="gap-2.5 text-[13px]"
                        >
                          <option.icon className="size-3.5 shrink-0 text-muted-foreground" />
                          <span className="min-w-0 flex-1">
                            <span className="flex min-w-0 items-center gap-1.5">
                              <span className="truncate">{option.name ?? option.id}</span>
                              <BlockedBadge state={option.blocked} compact />
                            </span>
                            <span className="block truncate text-[11px] text-muted-foreground">
                              <span className="font-mono">{option.id}</span>
                              {option.detail ? ` · ${option.detail}` : null}
                            </span>
                          </span>
                          {option.opens ? (
                            <ChevronRight className="size-3.5 shrink-0 text-muted-foreground" />
                          ) : option.id === selected ? (
                            <Check className="size-3.5 shrink-0" />
                          ) : null}
                        </CommandItem>
                      ))}
                  </CommandGroup>
                ))
              )}
            </CommandList>
          </Command>
        </PopoverContent>
      </Popover>
    </div>
  )
}

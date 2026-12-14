import { useEffect, useState } from 'react'
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from '@/components/ui/select'
import { resourceKindOf } from '@/lib/admin/resources'
import { PaneSearch } from './Pane'
import { ResourceSelector } from './Selectors'

const ALL = '__all__'

/** Compact select for a list filter; "All" clears it. */
export function FilterSelect({
  label,
  value,
  onChange,
  options,
  allLabel = 'All',
}: {
  label: string
  value: string | undefined
  onChange: (value: string | undefined) => void
  options: readonly { value: string; label: string }[]
  allLabel?: string
}) {
  return (
    <Select
      value={value || ALL}
      onValueChange={(next) => onChange(next === ALL ? undefined : next)}
    >
      <SelectTrigger className="h-8 w-auto min-w-[9rem] gap-2 text-[13px]" aria-label={label}>
        <span className="text-muted-foreground">{label}:</span>
        <SelectValue />
      </SelectTrigger>
      <SelectContent>
        <SelectItem value={ALL} className="text-[13px]">
          {allLabel}
        </SelectItem>
        {options.map((option) => (
          <SelectItem key={option.value} value={option.value} className="text-[13px]">
            {option.label}
          </SelectItem>
        ))}
      </SelectContent>
    </Select>
  )
}

/**
 * A filter typed into a box: an exact ID, or a search. It applies after a
 * short pause and keeps the URL as the source of truth.
 */
export function IdFilter({
  value,
  onChange,
  placeholder,
  className,
  inputClassName,
}: {
  value: string | undefined
  onChange: (value: string | undefined) => void
  placeholder: string
  className?: string
  inputClassName?: string
}) {
  const [draft, setDraft] = useState(value ?? '')
  useEffect(() => setDraft(value ?? ''), [value])
  useEffect(() => {
    const next = draft.trim() || undefined
    if (next === (value || undefined)) return
    const timer = window.setTimeout(() => onChange(next), 250)
    return () => window.clearTimeout(timer)
  }, [draft, onChange, value])
  return (
    <PaneSearch
      value={draft}
      onChange={setDraft}
      placeholder={placeholder}
      className={className}
      inputClassName={inputClassName}
    />
  )
}

/**
 * A resource: its type, then one resource of that type by ID, joined into
 * one control because an ID means nothing without its type. Changing the
 * type clears the ID. With a project, the resource is picked from the
 * project's own list.
 */
export function ResourceFilter({
  type,
  id,
  types,
  onChange,
  projectId,
  organizationId,
}: {
  type: string | undefined
  id: string | undefined
  types: readonly { value: string; label: string }[]
  onChange: (next: { type: string | undefined; id: string | undefined }) => void
  projectId?: string
  organizationId?: string
}) {
  const label = types.find((option) => option.value === type)?.label
  // `Sites` names one as `Site ID`.
  const noun = label?.endsWith('s') ? label.slice(0, -1) : label
  return (
    <div className="flex min-w-0 shrink items-center" role="group" aria-label="Resource">
      <Select
        value={type || ALL}
        onValueChange={(next) => onChange({ type: next === ALL ? undefined : next, id: undefined })}
      >
        <SelectTrigger
          className="h-8 w-auto min-w-[9rem] gap-2 rounded-e-none text-[13px]"
          aria-label="Resource type"
        >
          <span className="text-muted-foreground">Resource:</span>
          <SelectValue />
        </SelectTrigger>
        <SelectContent>
          <SelectItem value={ALL} className="text-[13px]">
            All
          </SelectItem>
          {types.map((option) => (
            <SelectItem key={option.value} value={option.value} className="text-[13px]">
              {option.label}
            </SelectItem>
          ))}
        </SelectContent>
      </Select>
      {projectId && type && resourceKindOf(type) ? (
        <ResourceSelector
          variant="filter"
          projectId={projectId}
          organizationId={organizationId}
          type={type}
          value={id}
          onChange={(next) => onChange({ type, id: next })}
          emptyLabel="All"
          className="rounded-s-none border-s-0"
        />
      ) : (
        <IdFilter
          value={id}
          onChange={(next) => onChange({ type, id: next })}
          placeholder={noun ? `${noun} ID` : 'Resource ID'}
          className="w-[10rem]"
          inputClassName="rounded-s-none border-s-0"
        />
      )}
    </div>
  )
}

/** Text-matching search for lists the API searches (`search` param). */
export function SearchFilter({
  value,
  onChange,
  placeholder,
}: {
  value: string
  onChange: (value: string) => void
  placeholder: string
}) {
  return <PaneSearch value={value} onChange={onChange} placeholder={placeholder} />
}

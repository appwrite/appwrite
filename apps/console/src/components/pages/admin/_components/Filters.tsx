import { useEffect, useState } from 'react'
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from '@/components/ui/select'
import { PaneSearch } from './Pane'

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
}: {
  value: string | undefined
  onChange: (value: string | undefined) => void
  placeholder: string
}) {
  const [draft, setDraft] = useState(value ?? '')
  useEffect(() => setDraft(value ?? ''), [value])
  useEffect(() => {
    const next = draft.trim() || undefined
    if (next === (value || undefined)) return
    const timer = window.setTimeout(() => onChange(next), 250)
    return () => window.clearTimeout(timer)
  }, [draft, onChange, value])
  return <PaneSearch value={draft} onChange={setDraft} placeholder={placeholder} />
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

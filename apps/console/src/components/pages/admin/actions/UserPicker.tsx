import { useState } from 'react'
import { useQuery } from '@tanstack/react-query'
import type { Models } from '@appwrite.io/console'
import { InitialsAvatar } from '@/components/global/shared/Avatar'
import { Button } from '@/components/ui/button'
import { Input } from '@/components/ui/input'
import { useDebouncedValue } from '@/lib/hooks/useDebouncedValue'
import { adminUserLookupQueryOptions } from '@/lib/react-query/hooks/admin'
import { Field } from './ActionDialog'

/**
 * A console user picked by email, name or ID. A link that names a user ID
 * (`?userId=`) picks that user once it loads.
 */
export function useUserPicker(initial: string) {
  const [term, setTerm] = useState(initial)
  const debounced = useDebouncedValue(term.trim(), 200)
  const lookup = useQuery(adminUserLookupQueryOptions(debounced))
  const [selected, setSelected] = useState<Models.User | null>(null)
  const exact =
    lookup.data?.length === 1 && lookup.data[0]!.$id === debounced
      ? lookup.data[0]!
      : null
  const user = selected ?? exact

  return {
    term,
    setTerm,
    debounced,
    lookup,
    user,
    select: setSelected,
    clear: () => {
      setSelected(null)
      setTerm('')
    },
  }
}

export type UserPickerState = ReturnType<typeof useUserPicker>

/** The picked user as a card, or a search field with its matches. */
export function UserPicker({
  picker,
  id,
}: {
  picker: UserPickerState
  id: string
}) {
  const { term, setTerm, debounced, lookup, user, select, clear } = picker

  if (user) {
    return (
      <div className="flex items-center gap-3 rounded-lg border border-border bg-muted/30 px-3 py-2.5">
        <InitialsAvatar name={user.name || user.email} size="sm" />
        <div className="min-w-0 flex-1">
          <p className="truncate text-[13px] font-medium text-foreground">
            {user.name || user.email || user.$id}
          </p>
          <p className="truncate font-mono text-[11px] text-muted-foreground">
            {user.name ? `${user.email} · ${user.$id}` : user.$id}
          </p>
        </div>
        <Button
          type="button"
          variant="ghost"
          size="sm"
          className="h-8 text-[13px]"
          onClick={clear}
        >
          Change
        </Button>
      </div>
    )
  }

  return (
    <Field label="Console user" htmlFor={id}>
      <Input
        id={id}
        value={term}
        onChange={(e) => setTerm(e.target.value)}
        placeholder="Email, name or user ID"
        className="h-9 text-[13px]"
        autoComplete="off"
        autoFocus
      />
      {debounced.length > 1 ? (
        <div className="mt-2 max-h-56 overflow-y-auto overscroll-auto rounded-lg border border-border">
          {lookup.isPending ? (
            <p className="px-3 py-2.5 text-[13px] text-muted-foreground">
              Searching
            </p>
          ) : (lookup.data ?? []).length === 0 ? (
            <p className="px-3 py-2.5 text-[13px] text-muted-foreground">
              No console user matches “{debounced}”.
            </p>
          ) : (
            (lookup.data ?? []).map((match) => (
              <button
                key={match.$id}
                type="button"
                onClick={() => select(match)}
                className="flex w-full cursor-pointer items-center gap-3 border-b border-border px-3 py-2 text-start last:border-b-0 hover:bg-accent/60"
              >
                <InitialsAvatar name={match.name || match.email} size="xs" />
                <span className="min-w-0 flex-1">
                  <span className="block truncate text-[13px] text-foreground">
                    {match.name || match.email || match.$id}
                  </span>
                  <span className="block truncate font-mono text-[11px] text-muted-foreground">
                    {match.name ? match.email : match.$id}
                  </span>
                </span>
                {match.impersonator ? (
                  <span className="shrink-0 text-[11px] text-muted-foreground">
                    Staff
                  </span>
                ) : null}
              </button>
            ))
          )}
        </div>
      ) : null}
    </Field>
  )
}

import { useCallback } from 'react'
import { useNavigate, useSearch } from '@tanstack/react-router'
import {
  compactSearch,
  withoutAction,
  type AdminAction,
  type AdminActionSearch,
  type AdminSearch,
} from '@/lib/admin/search'

/**
 * The Admin page's URL state: the open section, list filters and the open
 * action. Every change goes through the URL, so a reload or a shared link
 * lands on the same view.
 */
export function useAdminSearch() {
  const search = useSearch({ strict: false }) as AdminSearch
  const navigate = useNavigate()

  const setSearch = useCallback(
    (patch: Partial<AdminSearch>, options?: { replace?: boolean }) =>
      void navigate({
        to: '.',
        search: (prev: AdminSearch) => compactSearch({ ...prev, ...patch }),
        replace: options?.replace ?? true,
      }),
    [navigate],
  )

  const openAction = useCallback(
    (action: AdminAction, fields: AdminActionSearch = {}) =>
      void navigate({
        to: '.',
        search: (prev: AdminSearch) =>
          compactSearch({ ...withoutAction(prev), ...fields, action }),
      }),
    [navigate],
  )

  const closeAction = useCallback(
    () =>
      void navigate({
        to: '.',
        search: (prev: AdminSearch) => withoutAction(prev),
        replace: true,
      }),
    [navigate],
  )

  return { search, setSearch, openAction, closeAction }
}

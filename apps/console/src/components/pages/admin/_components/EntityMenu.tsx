import { useCallback } from 'react'
import { useQueryClient } from '@tanstack/react-query'
import { useNavigate } from '@tanstack/react-router'
import { Pin, PinOff, ShieldBan } from 'lucide-react'
import {
  ADMIN_ENTITY_LABELS,
  ADMIN_ENTITY_SECTIONS,
  adminEntityPath,
  useAdminEntities,
  type AdminEntity,
} from '@/lib/admin/entities'
import {
  adminOrganizationQueryOptions,
  adminUserQueryOptions,
} from '@/lib/react-query/hooks/admin'
import type { AdminMenu, AdminMenuItem } from './RowMenu'

type Extras = {
  /** Actions on this row, before Pin. */
  actions?: AdminMenuItem[]
  /** More values to copy, after the name. */
  values?: AdminMenu['copy']['values']
  /** The row as the API returned it; users and organizations fetch their own. */
  json?: () => unknown
}

/**
 * The menu of a user, an organization or a project wherever one is listed:
 * its page's sections, Pin, Copy, open in a new tab or window, and Block,
 * which opens on the entity's page.
 */
export function useEntityMenu() {
  const navigate = useNavigate()
  const queryClient = useQueryClient()
  const { isPinned, togglePinned } = useAdminEntities()

  return useCallback(
    (entity: AdminEntity, { actions = [], values, json }: Extras = {}): AdminMenu => {
      const noun = ADMIN_ENTITY_LABELS[entity.kind].toLowerCase()
      const pinned = isPinned(entity)
      const fetched =
        entity.kind === 'user'
          ? () => queryClient.fetchQuery(adminUserQueryOptions(entity.id))
          : entity.kind === 'organization'
            ? () => queryClient.fetchQuery(adminOrganizationQueryOptions(entity.id))
            : undefined
      return {
        noun,
        tabs: ADMIN_ENTITY_SECTIONS[entity.kind].map((section) => ({
          label: section.label,
          icon: section.icon,
          onSelect: () =>
            void navigate({ href: adminEntityPath(entity, { section: section.id }) }),
        })),
        actions: [
          ...actions,
          {
            label: pinned ? 'Unpin' : 'Pin',
            icon: pinned ? PinOff : Pin,
            onSelect: () => togglePinned(entity),
          },
        ],
        copy: { id: entity.id, name: entity.name, values, json: json ?? fetched },
        href: adminEntityPath(entity),
        last: [
          {
            label: `Block ${noun}`,
            icon: ShieldBan,
            // Block acts on the page's entity, so it opens there.
            onSelect: () =>
              void navigate({ href: adminEntityPath(entity, { action: 'block' }) }),
          },
        ],
      }
    },
    [isPinned, navigate, queryClient, togglePinned],
  )
}

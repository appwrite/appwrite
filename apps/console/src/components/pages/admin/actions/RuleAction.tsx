import { useState } from 'react'
import { rulePresetFromSearch } from '@/lib/admin/firewall-rule'
import type { AdminSearch } from '@/lib/admin/search'
import { RuleDrawer } from '../firewall/RuleDrawer'

/**
 * The Console rule form, filled in from the URL. The link never creates the
 * rule: an operator reads it, changes it if needed, and creates it.
 */
export function RuleAction({
  search,
  onClose,
}: {
  search: AdminSearch
  onClose: () => void
}) {
  // Read once, so typing in the form is never overwritten by the URL.
  const [preset] = useState(() => rulePresetFromSearch(search))
  return (
    <RuleDrawer
      open
      onOpenChange={(open) => !open && onClose()}
      rule={null}
      preset={preset}
    />
  )
}

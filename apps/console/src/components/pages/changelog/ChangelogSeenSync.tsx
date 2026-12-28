'use client'

import type { Models } from '@appwrite.io/console'
import { useEffect } from 'react'
import { useAuth } from '@/components/global/auth/RequireAuth'
import { useChangelogReads } from '@/hooks/use-changelog-reads'
import { markChangelogSeen } from '@/lib/changelog/nav-badge'

export function ChangelogSeenSync({
  entries,
}: {
  entries: { slug: string }[]
}) {
  const { account, isFetched } = useAuth()
  const accountId = (account as Models.User | undefined)?.$id
  const { mark } = useChangelogReads(accountId)
  useEffect(() => {
    if (accountId) mark(entries.map((entry) => entry.slug))
    else if (isFetched) markChangelogSeen()
  }, [accountId, entries, isFetched, mark])
  return null
}

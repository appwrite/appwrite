import { useCallback } from 'react'
import { useQuery, useQueryClient } from '@tanstack/react-query'
import { queueReceipts, syncReceipts } from '@/lib/appwrite/receipts'

export function useChangelogReads(accountId?: string) {
  const client = useQueryClient()
  const key = ['receipts', 'changelog', accountId]
  const {
    data: seen,
    isError,
    fetchStatus,
  } = useQuery({
    queryKey: key,
    queryFn: () =>
      syncReceipts(
        'changelog',
        accountId!,
        client.getQueryData(key) !== undefined,
      ),
    enabled: !!accountId && typeof window !== 'undefined',
    staleTime: 0,
    refetchOnWindowFocus: true,
    refetchInterval: 60_000,
  })
  const mark = useCallback(
    (slugs: string[]) => {
      if (!accountId) return
      const key = ['receipts', 'changelog', accountId]
      const previous = client.getQueryData<string[]>(key) ?? []
      const added = slugs.filter((slug) => !previous.includes(slug))
      if (!added.length) return
      queueReceipts('changelog', accountId, added)
      client.setQueryData(key, [...previous, ...added])
      void client.invalidateQueries({ queryKey: key })
    },
    [accountId, client],
  )
  return { seen, mark, offline: isError || fetchStatus === 'paused' }
}

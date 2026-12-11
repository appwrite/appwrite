import { fetchConsoleAccount } from '@/lib/console-account-get'
import { sdk } from '@/lib/appwrite/sdk'

const prefixFor = (accountId: string) =>
  `console.changelog.pending:${accountId}:`

// Separate keys let two offline tabs enqueue different entries without replacing each other's reads.
export function queueChangelogReads(accountId: string, slugs: string[]) {
  for (const slug of slugs)
    localStorage.setItem(prefixFor(accountId) + slug, '1')
}

export async function syncChangelogReads(
  accountId: string,
  refreshAccount: boolean,
): Promise<string[]> {
  const prefix = prefixFor(accountId)
  const pending = Object.keys(localStorage).filter((key) =>
    key.startsWith(prefix),
  )
  const batch = pending.slice(0, 100)
  if (!batch.length) {
    const account = await fetchConsoleAccount({ force: refreshAccount })
    if (account.$id !== accountId)
      throw new Error('The signed-in account changed.')
    const prefs = account.prefs
    const seen =
      prefs && 'console.changelog.seen' in prefs
        ? prefs['console.changelog.seen']
        : undefined
    return Array.isArray(seen)
      ? seen.filter((slug): slug is string => typeof slug === 'string')
      : []
  }
  const { client } = sdk.forConsole
  const url = new URL(client.config.endpoint + '/account/changelog/receipts')
  const result = (await client.call(
    'patch',
    url,
    { 'content-type': 'application/json' },
    { accountId, slugs: batch.map((key) => key.slice(prefix.length)) },
  )) as { slugs: string[] }
  for (const key of batch) localStorage.removeItem(key)
  return [
    ...new Set([
      ...result.slugs,
      ...pending.slice(batch.length).map((key) => key.slice(prefix.length)),
    ]),
  ]
}

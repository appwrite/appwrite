import { sdk } from '@/lib/appwrite/sdk'

const prefixFor = (accountId: string) =>
  `console.changelog.pending:${accountId}:`

// Separate keys let two offline tabs enqueue different entries without replacing each other's reads.
export function queueChangelogReads(accountId: string, slugs: string[]) {
  for (const slug of slugs)
    localStorage.setItem(prefixFor(accountId) + slug, '1')
}

export async function syncChangelogReads(accountId: string): Promise<string[]> {
  const prefix = prefixFor(accountId)
  const pending = Object.keys(localStorage).filter((key) =>
    key.startsWith(prefix),
  )
  const batch = pending.slice(0, 100)
  const { client } = sdk.forConsole
  const url = new URL(client.config.endpoint + '/account/changelog/seen')
  const result = (await client.call(
    batch.length ? 'put' : 'get',
    url,
    { 'content-type': 'application/json' },
    batch.length
      ? { accountId, slugs: batch.map((key) => key.slice(prefix.length)) }
      : { accountId },
  )) as { slugs: string[] }
  for (const key of batch) localStorage.removeItem(key)
  return [
    ...new Set([
      ...result.slugs,
      ...pending.slice(batch.length).map((key) => key.slice(prefix.length)),
    ]),
  ]
}

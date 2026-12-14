import fs from 'node:fs'
import path from 'node:path'
import { fileURLToPath } from 'node:url'

const packageRoot = path.resolve(
  path.dirname(fileURLToPath(import.meta.url)),
  '../../..',
)

const changelogEntriesDirectory = path.join(
  packageRoot,
  'src/content/changelog/entries',
)

function readChangelogEntryPathsFromDirectories(
  directories: string[],
): string[] {
  const slugs = new Set<string>()

  for (const directory of directories) {
    if (!fs.existsSync(directory)) continue

    for (const entry of fs.readdirSync(directory, { withFileTypes: true })) {
      if (
        entry.isFile() &&
        (entry.name.endsWith('.markdoc') || entry.name.endsWith('.html'))
      ) {
        slugs.add(entry.name.replace(/\.(markdoc|html)$/, ''))
      } else if (
        entry.isDirectory() &&
        fs.existsSync(path.join(directory, entry.name, 'index.html'))
      ) {
        slugs.add(entry.name)
      }
    }
  }

  return [...slugs].sort().map((slug) => `/changelog/entry/${slug}`)
}

/** Build-time paths from source markdoc files. */
export function getChangelogEntryPrerenderPaths(): string[] {
  return readChangelogEntryPathsFromDirectories([changelogEntriesDirectory])
}

/** Runtime paths from prerendered client HTML output. */
export function getChangelogEntryPrerenderPathsFromClient(
  clientDirectory: string,
): string[] {
  return readChangelogEntryPathsFromDirectories([
    path.join(clientDirectory, 'changelog/entry'),
  ])
}

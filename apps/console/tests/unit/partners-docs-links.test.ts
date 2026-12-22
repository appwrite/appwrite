import { readdirSync, readFileSync } from 'node:fs'
import path from 'node:path'
import { describe, expect, test } from 'bun:test'

const contentRoot = path.join(import.meta.dir, '../../src/content')
const partnersDocs = path.join(contentRoot, 'docs', 'partners')

function markdownFiles(directory: string): string[] {
  return readdirSync(directory, { withFileTypes: true }).flatMap((entry) => {
    const fullPath = path.join(directory, entry.name)
    if (entry.isDirectory()) {
      return fullPath === partnersDocs ? [] : markdownFiles(fullPath)
    }
    return /\.(markdoc|md)$/.test(entry.name) ? [fullPath] : []
  })
}

describe('public content', () => {
  // The Partners docs are off by default, and the docs route sends every
  // /docs/partners URL to /docs. A public page that links into them is a
  // dead link for most readers.
  test('does not link into the Partners docs', () => {
    const links = markdownFiles(contentRoot).flatMap((file) =>
      Array.from(
        readFileSync(file, 'utf8').matchAll(/(?<![\w./-])\/docs\/partners\b[^\s)"']*/g),
        (match) => `${path.relative(contentRoot, file)}: ${match[0]}`,
      ),
    )

    expect(links).toEqual([])
  })
})

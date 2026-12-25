import { readdirSync, readFileSync } from 'node:fs'
import path from 'node:path'
import { describe, expect, test } from 'bun:test'

const contentRoot = path.join(import.meta.dir, '../../src/content')
const partnersDocs = path.join(contentRoot, 'docs', 'partners')
const partnersPath = '/docs/partners'
const nameCharacters =
  'abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789_-'
const linkEnds = [' ', '\n', '\r', '\t', ')', '"', "'"]

function markdownFiles(directory: string): string[] {
  return readdirSync(directory, { withFileTypes: true }).flatMap((entry) => {
    const fullPath = path.join(directory, entry.name)
    if (entry.isDirectory()) {
      return fullPath === partnersDocs ? [] : markdownFiles(fullPath)
    }
    return entry.name.endsWith('.markdoc') || entry.name.endsWith('.md')
      ? [fullPath]
      : []
  })
}

function partnersLinks(text: string): string[] {
  const links: string[] = []
  let start = text.indexOf(partnersPath)
  while (start !== -1) {
    const before = start > 0 ? text[start - 1] : ' '
    const next = text[start + partnersPath.length] ?? ' '
    // Skip a longer path that contains this one, such as the public image
    // /images/docs/partners/..., and a sibling such as /docs/partners-home.
    const insideLongerPath = (nameCharacters + './').includes(before)
    const isSibling = nameCharacters.includes(next)
    if (!insideLongerPath && !isSibling) {
      let end = start + partnersPath.length
      while (end < text.length && !linkEnds.includes(text[end])) end++
      links.push(text.slice(start, end))
    }
    start = text.indexOf(partnersPath, start + partnersPath.length)
  }
  return links
}

describe('public content', () => {
  // The Partners docs are off by default, and the docs route sends every
  // /docs/partners URL to /docs. A public page that links into them is a
  // dead link for most readers.
  test('does not link into the Partners docs', () => {
    const links = markdownFiles(contentRoot).flatMap((file) =>
      partnersLinks(readFileSync(file, 'utf8')).map(
        (link) => `${path.relative(contentRoot, file)}: ${link}`,
      ),
    )

    expect(links).toEqual([])
  })
})

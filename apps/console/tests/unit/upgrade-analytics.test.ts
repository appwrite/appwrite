import { describe, expect, test } from 'bun:test'
import { readdirSync, readFileSync } from 'node:fs'
import { join, relative } from 'node:path'
import { ANALYTICS_ACTIONS } from '../../src/lib/analytics-actions'

const ROOT = join(import.meta.dir, '../..')
const SRC = join(ROOT, 'src')
const UPGRADE_SUFFIX = ' Upgrade Clicked'

function listSourceFiles(dir: string): string[] {
  return readdirSync(dir, { withFileTypes: true }).flatMap((entry) => {
    const path = join(dir, entry.name)
    if (entry.isDirectory()) return listSourceFiles(path)
    return /\.(ts|tsx)$/.test(entry.name) ? [path] : []
  })
}

const upgradeActions = Object.entries(ANALYTICS_ACTIONS)
  .filter(([, name]) => name.endsWith(UPGRADE_SUFFIX))
  .map(([id]) => id)

const sources = listSourceFiles(SRC)
  .filter((path) => !path.endsWith('analytics-actions.ts'))
  .map((path) => ({
    path: relative(ROOT, path),
    text: readFileSync(path, 'utf8'),
  }))

describe('upgrade button analytics', () => {
  test('every analytics event name is unique', () => {
    const names = Object.values(ANALYTICS_ACTIONS)
    expect(new Set(names).size).toBe(names.length)
  })

  test('upgrade events share a suffix the CEO report can match', () => {
    expect(upgradeActions.length).toBeGreaterThan(0)
    for (const id of upgradeActions) {
      expect(id.endsWith('-upgrade')).toBe(true)
    }
  })

  test.each(upgradeActions)('%s tags exactly one upgrade button', (id) => {
    const files = sources
      .filter(({ text }) => text.includes(`'${id}'`) || text.includes(`"${id}"`))
      .map(({ path }) => path)
    expect(files).toHaveLength(1)
  })

  test('the shared Upgrade Clicked event is retired', () => {
    const users = sources
      .filter(({ text }) => text.includes("'upgrade-clicked'"))
      .map(({ path }) => path)
    expect(users).toEqual([])
  })
})

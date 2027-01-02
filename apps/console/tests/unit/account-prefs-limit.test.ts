import { describe, expect, test } from 'bun:test'
import {
  APPWRITE_ACCOUNT_PREFS_MAX_BYTES,
  fitAccountPrefsForWrite,
  getAccountPrefsPayloadByteSize,
  getCliShellHistoryKey,
  getPostgresQueryHistoryKey,
  isAccountPrefsPayloadWithinLimit,
  MAX_CLI_SHELL_HISTORY_CHARS,
  mergeCliShellHistoryIntoPrefs,
  parseCliShellHistory,
  parsePostgresQueryHistory,
} from '../../src/lib/user-prefs-keys'

const commands = (count: number, length: number) =>
  Array.from({ length: count }, (_, i) => `${i} `.padEnd(length, 'x'))

const queries = (count: number, length: number) =>
  Array.from({ length: count }, (_, i) => ({
    id: `q${i}`,
    sql: 'x'.repeat(length),
    ranAt: count - i,
  }))

describe('getAccountPrefsPayloadByteSize', () => {
  test('counts what PHP json_encode writes', () => {
    // strlen(json_encode([...])) in PHP.
    expect(getAccountPrefsPayloadByteSize({ a: 'b' })).toBe(9)
    expect(getAccountPrefsPayloadByteSize({ a: '/x/' })).toBe(13)
    expect(getAccountPrefsPayloadByteSize({ a: 'é日😀' })).toBe(32)
    expect(getAccountPrefsPayloadByteSize({ a: '"\n' })).toBe(12)
  })
})

describe('fitAccountPrefsForWrite', () => {
  test('leaves prefs that fit as they are', () => {
    const prefs = {
      organization: 'org1',
      [getCliShellHistoryKey('p1')]: JSON.stringify(commands(200, 100)),
    }
    expect(fitAccountPrefsForWrite(prefs)).toEqual(prefs)
  })

  test('drops the oldest commands so another setting can be saved', () => {
    const history = commands(200, 325)
    const next = fitAccountPrefsForWrite({
      organization: 'org1',
      'console.savedFilters.sites': '[]',
      [getCliShellHistoryKey('p1')]: JSON.stringify(history),
    })
    expect(getAccountPrefsPayloadByteSize(next)).toBeLessThanOrEqual(
      APPWRITE_ACCOUNT_PREFS_MAX_BYTES,
    )
    expect(next.organization).toBe('org1')
    expect(next['console.savedFilters.sites']).toBe('[]')
    expect(parseCliShellHistory(next, 'p1')).toEqual(history.slice(-100))
  })

  test('keeps the newest queries, which are stored first', () => {
    const history = queries(30, 3000)
    const next = fitAccountPrefsForWrite({
      [getPostgresQueryHistoryKey('db1')]: JSON.stringify(history),
    })
    expect(parsePostgresQueryHistory(next, 'db1')).toEqual(history.slice(0, 15))
  })

  test('takes from the longest history first', () => {
    const short = JSON.stringify(commands(5, 20))
    const next = fitAccountPrefsForWrite({
      [getCliShellHistoryKey('p1')]: JSON.stringify(commands(200, 400)),
      [getCliShellHistoryKey('p2')]: short,
    })
    expect(next[getCliShellHistoryKey('p2')]).toBe(short)
  })

  test('never drops saved queries or open editor tabs', () => {
    const prefs = {
      'console.postgresSavedQueries.db1': 'x'.repeat(40000),
      'console.postgresSqlEditorState.db1': 'x'.repeat(40000),
    }
    const full = { ...prefs, [getCliShellHistoryKey('p1')]: 'not json' }
    expect(fitAccountPrefsForWrite(full)).toEqual(prefs)
    expect(isAccountPrefsPayloadWithinLimit(full)).toBe(false)
  })
})

describe('mergeCliShellHistoryIntoPrefs', () => {
  test('keeps the newest commands within the length budget', () => {
    const history = commands(200, 1000)
    const next = mergeCliShellHistoryIntoPrefs({}, 'p1', history)
    expect(parseCliShellHistory(next, 'p1')).toEqual(
      history.slice(-MAX_CLI_SHELL_HISTORY_CHARS / 1000),
    )
  })

  test('skips one huge command but keeps the older ones', () => {
    const huge = 'x'.repeat(MAX_CLI_SHELL_HISTORY_CHARS + 1)
    const next = mergeCliShellHistoryIntoPrefs({}, 'p1', ['a', huge, 'b'])
    expect(parseCliShellHistory(next, 'p1')).toEqual(['a', 'b'])
  })
})

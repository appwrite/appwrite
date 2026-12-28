import { expect, test } from 'bun:test'
import {
  copyFileSync,
  mkdirSync,
  mkdtempSync,
  rmSync,
  writeFileSync,
} from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'

test('lint rejects even an empty type baseline in the Console root', () => {
  const root = mkdtempSync(join(tmpdir(), 'console-types-'))
  try {
    mkdirSync(join(root, 'scripts'))
    const script = 'scripts/lint-no-type-baseline.ts'
    copyFileSync(join(import.meta.dir, '../..', script), join(root, script))
    const lint = () => Bun.spawnSync([process.execPath, script], { cwd: root })

    expect(lint().exitCode).toBe(0)
    writeFileSync(join(root, 'types-baseline.json'), '{}')
    const result = lint()
    expect(result.exitCode).toBe(1)
    expect(result.stderr.toString()).toContain('types-baseline.json')
  } finally {
    rmSync(root, { force: true, recursive: true })
  }
})

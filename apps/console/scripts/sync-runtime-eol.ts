/**
 * Copies upstream end-of-life dates from open-runtimes into
 * src/lib/docs/runtimes.json, so the docs tables and runtime-stages.json don't
 * rely on hand-copied dates.
 *
 * open-runtimes keeps an `eol` on every build version in ci/runtimes.toml and
 * its runtime lifecycle workflow keeps it in line with upstream. Only runtimes
 * whose `policy` is `fixed` are synced: the others show no dates in the docs.
 *
 *   bun run sync:runtime-eol           write changed dates
 *   bun run sync:runtime-eol --check   exit 1 when a date differs
 *
 * OPEN_RUNTIMES_TOML overrides the source (a path or URL).
 */
import { readFile, writeFile } from 'node:fs/promises'
import { dirname, join } from 'node:path'
import { fileURLToPath } from 'node:url'

const ROOT = join(dirname(fileURLToPath(import.meta.url)), '..')
const DATA_FILE = join(ROOT, 'src', 'lib', 'docs', 'runtimes.json')
const SOURCE =
  process.env.OPEN_RUNTIMES_TOML ??
  'https://raw.githubusercontent.com/open-runtimes/open-runtimes/main/ci/runtimes.toml'

interface Version {
  key: string
  eol: string | null
}

interface Runtime {
  id: string
  policy: 'fixed' | 'release' | 'none'
  versions: Version[]
}

type Toml = Record<
  string,
  { build?: { versions?: Record<string, { eol?: string | false }> } }
>

async function source(): Promise<string> {
  if (!SOURCE.startsWith('http')) return readFile(SOURCE, 'utf-8')
  const response = await fetch(SOURCE)
  if (!response.ok) throw new Error(`${SOURCE} returned ${response.status}`)
  return response.text()
}

const check = process.argv.includes('--check')
const text = await readFile(DATA_FILE, 'utf-8')
const data: { runtimes: Runtime[] } = JSON.parse(text)
const toml = Bun.TOML.parse(await source()) as Toml

const changes: string[] = []
for (const runtime of data.runtimes) {
  if (runtime.policy !== 'fixed') continue
  for (const version of runtime.versions) {
    const build =
      toml[runtime.id]?.build?.versions?.[
        version.key.slice(runtime.id.length + 1)
      ]
    // No longer built by open-runtimes: keep the date the docs have.
    if (!build) continue
    if (build.eol === undefined)
      throw new Error(`${version.key} has no eol in ${SOURCE}`)
    const eol = build.eol === false ? null : build.eol
    if (eol === version.eol) continue
    changes.push(`${version.key}: ${version.eol ?? 'none'} -> ${eol ?? 'none'}`)
    version.eol = eol
  }
}

changes.forEach((change) => console.log(change))
if (check) {
  if (changes.length) {
    console.error(
      `${changes.length} end-of-life date(s) differ from open-runtimes; run bun run sync:runtime-eol.`,
    )
    process.exit(1)
  }
} else if (changes.length) {
  await writeFile(DATA_FILE, `${JSON.stringify(data, null, 2)}\n`, 'utf-8')
  // Keep the file's formatting, so the diff shows only the dates.
  const prettier = Bun.spawnSync(['bunx', 'prettier', '--write', DATA_FILE], {
    cwd: ROOT,
    stderr: 'pipe',
  })
  if (prettier.exitCode !== 0) {
    throw new Error(
      `Prettier failed on ${DATA_FILE} (${prettier.exitCode}): ${prettier.stderr.toString().trim()}`,
    )
  }
}
console.log(
  `${changes.length} end-of-life date(s) ${check ? 'differ' : 'updated'}.`,
)

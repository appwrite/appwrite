/**
 * Renders the runtime version tables from src/lib/docs/runtimes.json into docs
 * partials: runtimes-schedule.md and runtimes-unscheduled.md for the runtime
 * lifecycle page, and runtimes-<id>.md for each section of the runtimes page.
 * Run: bun run generate:runtime-docs (also part of generate:docs)
 */
import { readFile, readdir, unlink, writeFile } from 'node:fs/promises'
import { dirname, join } from 'node:path'
import { fileURLToPath } from 'node:url'

const __dirname = dirname(fileURLToPath(import.meta.url))
const ROOT = join(__dirname, '..')
const DATA_FILE = join(ROOT, 'src', 'lib', 'docs', 'runtimes.json')
const PARTIALS_DIR = join(ROOT, 'src', 'content', 'docs-partials')
const PREFIX = 'runtimes-'

type Policy = 'fixed' | 'release' | 'none'

interface Version {
  key: string
  architectures: string[]
  eol: string | null
  deprecated?: boolean
  release?: 'lts' | 'sts'
}

interface Runtime {
  id: string
  name: string
  images: string
  policy: Policy
  eolSource?: { label: string; url: string }
  note?: string
  versions: Version[]
}

interface Data {
  schedule: {
    frozenAfterMonths: number
    migratedAfterMonths: number
    scheduledFromEol: string
  }
  cloud: { functions: string[]; sites: string[] }
  runtimes: Runtime[]
}

const MONTHS = [
  'Jan',
  'Feb',
  'Mar',
  'Apr',
  'May',
  'Jun',
  'Jul',
  'Aug',
  'Sep',
  'Oct',
  'Nov',
  'Dec',
]

function month(date: string, add = 0): string {
  const [year, m] = date.split('-').map(Number)
  const index = year * 12 + (m - 1) + add
  return `${MONTHS[index % 12]} ${Math.floor(index / 12)}`
}

function row(cells: string[]): string {
  return cells.map((cell) => `- ${cell}`).join('\n')
}

// Blank lines around rows keep Prettier from reflowing the Markdoc table.
function table(head: string[], rows: string[][]): string {
  return [
    '{% table %}',
    row(head),
    ...rows.flatMap((cells) => ['---', row(cells)]),
    '{% /table %}',
  ].join('\n\n')
}

const data: Data = JSON.parse(await readFile(DATA_FILE, 'utf-8'))
const functions = new Set(data.cloud.functions)
const sites = new Set(data.cloud.sites)
const { frozenAfterMonths, migratedAfterMonths, scheduledFromEol } =
  data.schedule

function label(version: Version): string {
  const tags = [
    version.release?.toUpperCase(),
    version.deprecated && 'deprecated',
  ].filter(Boolean)
  return tags.length
    ? `\`${version.key}\` (${tags.join(', ')})`
    : `\`${version.key}\``
}

function cloud(key: string): string {
  const products = [
    functions.has(key) && 'Functions',
    sites.has(key) && 'Sites',
  ].filter(Boolean)
  return products.length ? products.join(', ') : 'No'
}

const NO_EOL: Record<Policy, string> = {
  fixed: 'Not set',
  release: 'None',
  none: 'None',
}

function scheduled(
  runtime: Runtime,
  version: Version,
): version is Version & { eol: string } {
  return (
    runtime.policy === 'fixed' &&
    !!version.eol &&
    version.eol >= scheduledFromEol
  )
}

function stages(runtime: Runtime, version: Version): string[] {
  const eol = version.eol ? month(version.eol) : NO_EOL[runtime.policy]
  if (!scheduled(runtime, version)) return [eol, '—', '—']
  return [
    eol,
    month(version.eol, frozenAfterMonths),
    month(version.eol, migratedAfterMonths),
  ]
}

function list(items: string[]): string {
  return items.length < 2
    ? (items[0] ?? '')
    : `${items.slice(0, -1).join(', ')} and ${items.at(-1)}`
}

function code(key: string): string {
  return `\`${key}\``
}

function link(runtime: Runtime): string {
  return `[${runtime.name}](/docs/products/functions/runtimes#${runtime.id})`
}

// The most common set of architectures, then each version that differs from it.
function architectures(runtime: Runtime): string {
  const groups = new Map<string, string[]>()
  for (const version of runtime.versions) {
    const set = list(version.architectures)
    groups.set(set, [...(groups.get(set) ?? []), code(version.key)])
  }
  const [common, ...others] = [...groups].sort(
    (a, b) => b[1].length - a[1].length,
  )
  return [
    `Architectures: ${common[0]}.`,
    ...others.map(([set, keys]) => `${list(keys)}: ${set}.`),
  ].join(' ')
}

// Columns get no fixed widths: the table sizes to its content and fits the docs column.
// The unscheduled table lists bare version numbers, since keys wrap at their hyphen.
const STAGE_HEAD = ['End of life', 'Frozen', 'Migrated']
const files = new Map<string, string>()

files.set(
  `${PREFIX}schedule.md`,
  table(
    ['Runtime', 'Version', ...STAGE_HEAD],
    data.runtimes
      .flatMap((runtime) =>
        runtime.versions
          .filter((version) => scheduled(runtime, version))
          .map((version) => ({ runtime, version })),
      )
      .sort((a, b) => a.version.eol!.localeCompare(b.version.eol!))
      .map(({ runtime, version }) => [
        link(runtime),
        label(version),
        ...stages(runtime, version),
      ]),
  ),
)

files.set(
  `${PREFIX}unscheduled.md`,
  table(
    ['Runtime', 'Deprecated', 'Other versions'],
    data.runtimes.flatMap((runtime) => {
      const versions = runtime.versions.filter(
        (version) => !scheduled(runtime, version),
      )
      const numbers = (deprecated: boolean) =>
        versions
          .filter((version) => !!version.deprecated === deprecated)
          .map((version) => version.key.slice(runtime.id.length + 1))
          .join(', ') || '—'
      return versions.length
        ? [[link(runtime), numbers(true), numbers(false)]]
        : []
    }),
  ),
)

for (const runtime of data.runtimes) {
  const sources = [`Images: [openruntimes/${runtime.id}](${runtime.images}).`]
  if (runtime.eolSource)
    sources.push(
      `End-of-life dates: [${runtime.eolSource.label}](${runtime.eolSource.url}).`,
    )
  files.set(
    `${PREFIX}${runtime.id}.md`,
    [
      [runtime.note, architectures(runtime), ...sources]
        .filter(Boolean)
        .join(' '),
      '',
      table(
        ['Version', 'Appwrite Cloud', ...STAGE_HEAD],
        runtime.versions.map((version) => [
          label(version),
          cloud(version.key),
          ...stages(runtime, version),
        ]),
      ),
    ].join('\n'),
  )
}

for (const name of await readdir(PARTIALS_DIR)) {
  if (name.startsWith(PREFIX) && !files.has(name))
    await unlink(join(PARTIALS_DIR, name))
}
for (const [name, content] of files)
  await writeFile(join(PARTIALS_DIR, name), `${content}\n`, 'utf-8')

console.log(`Generated ${files.size} runtime partials`)

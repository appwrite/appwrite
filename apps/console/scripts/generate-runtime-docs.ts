/**
 * Renders the runtime version tables from src/lib/docs/runtimes.json into docs
 * partials: runtimes-overview.md for the runtime lifecycle page and
 * runtimes-<id>.md for each section of the runtimes page.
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
  return version.deprecated
    ? `\`${version.key}\` (deprecated)`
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
  fixed: 'Not set yet',
  release: 'Not published',
  none: 'None',
}

function stages(runtime: Runtime, version: Version): string[] {
  const eol = version.eol ? month(version.eol) : NO_EOL[runtime.policy]
  if (
    runtime.policy !== 'fixed' ||
    !version.eol ||
    version.eol < scheduledFromEol
  )
    return [eol, '—', '—']
  return [
    eol,
    month(version.eol, frozenAfterMonths),
    month(version.eol, migratedAfterMonths),
  ]
}

const STAGE_HEAD = ['End of life', 'Frozen', 'Migrated']
const files = new Map<string, string>()

files.set(
  `${PREFIX}overview.md`,
  table(
    ['Runtime {% width=110 %}', 'Version {% width=130 %}', ...STAGE_HEAD],
    data.runtimes.flatMap((runtime) =>
      runtime.versions.map((version, index) => [
        index === 0
          ? `[${runtime.name}](/docs/products/functions/runtimes#${runtime.id})`
          : '&nbsp;',
        label(version),
        ...stages(runtime, version),
      ]),
    ),
  ),
)

for (const runtime of data.runtimes) {
  const sources = [`Images: [openruntimes/${runtime.id}](${runtime.images})`]
  if (runtime.eolSource)
    sources.push(
      `End-of-life dates: [${runtime.eolSource.label}](${runtime.eolSource.url})`,
    )
  const intro = [runtime.note, `${sources.join('. ')}.`]
    .filter(Boolean)
    .join(' ')
  files.set(
    `${PREFIX}${runtime.id}.md`,
    [
      intro,
      '',
      table(
        [
          'Version {% width=130 %}',
          'Architectures {% width=180 %}',
          'Appwrite Cloud {% width=150 %}',
          ...STAGE_HEAD.map((label) => `${label} {% width=115 %}`),
        ],
        runtime.versions.map((version) => [
          label(version),
          version.architectures.join(' / '),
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

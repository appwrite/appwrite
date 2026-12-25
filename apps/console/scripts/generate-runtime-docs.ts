/**
 * Renders the runtime version tables from src/lib/docs/runtimes.json, and the
 * Sites framework defaults from app/config/frameworks.json, into docs partials:
 * - runtimes-summary.md: one row per runtime (runtimes and lifecycle pages);
 * - runtimes-schedule.md and runtimes-unscheduled.md (lifecycle page);
 * - runtimes-frameworks.md: one row per Sites framework (lifecycle and Sites
 *   frameworks pages);
 * - runtimes-<id>.md: each section of the runtimes page.
 * Run: bun run generate:runtime-docs (also part of generate:docs)
 */
import { readFile, readdir, unlink, writeFile } from 'node:fs/promises'
import { dirname, join } from 'node:path'
import { fileURLToPath } from 'node:url'

const __dirname = dirname(fileURLToPath(import.meta.url))
const ROOT = join(__dirname, '..')
const DATA_FILE = join(ROOT, 'src', 'lib', 'docs', 'runtimes.json')
const PARTIALS_DIR = join(ROOT, 'src', 'content', 'docs-partials')
// The console lives at apps/console in the appwrite repo. Override with
// APPWRITE_REPO to read the frameworks from another checkout.
const APPWRITE_REPO = process.env.APPWRITE_REPO ?? join(ROOT, '..', '..')
const FRAMEWORKS_FILE = join(APPWRITE_REPO, 'app', 'config', 'frameworks.json')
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

interface Framework {
  key: string
  name: string
  buildRuntime: string
  runtimes: string[]
}

interface Data {
  asOf: string
  schedule: {
    frozenAfterMonths: number
    migratedAfterMonths: number
    announced: string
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

// Deprecated versions get a footnote marker, explained under the table.
const DEPRECATED = '¹'
const DEPRECATED_NOTE = `${DEPRECATED} Deprecated: still runs, but no longer receives runtime updates.`

function longMonth(date: string, add = 0): string {
  const [year, m] = date.split('-').map(Number)
  return new Date(Date.UTC(year, m - 1 + add, 1)).toLocaleString('en-US', {
    month: 'long',
    year: 'numeric',
    timeZone: 'UTC',
  })
}

function row(cells: string[]): string {
  return cells.map((cell) => `- ${cell}`).join('\n')
}

// Blank lines around rows keep Prettier from reflowing the Markdoc table.
// A table with a deprecated version is followed by the footnote.
function table(head: string[], rows: string[][]): string {
  return [
    '{% table %}',
    row(head),
    ...rows.flatMap((cells) => ['---', row(cells)]),
    '{% /table %}',
    ...(rows.flat().some((cell) => cell.includes(DEPRECATED))
      ? [DEPRECATED_NOTE]
      : []),
  ].join('\n\n')
}

const data: Data = JSON.parse(await readFile(DATA_FILE, 'utf-8'))
const functions = new Set(data.cloud.functions)
const sites = new Set(data.cloud.sites)
const { frozenAfterMonths, migratedAfterMonths, announced } = data.schedule

function label(version: Version): string {
  const key = `\`${version.key}\`${version.deprecated ? DEPRECATED : ''}`
  return version.release ? `${key} (${version.release.toUpperCase()})` : key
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
  return runtime.policy === 'fixed' && !!version.eol
}

// Stages count from the end of life, or from the announcement of the schedule
// for versions already past it, whichever is later. Versions counted from the
// announcement month, including those reaching end of life later that month,
// form the first cohort: their dates are the same either way.
function counted(version: Version & { eol: string }): string {
  return version.eol > announced ? version.eol : announced
}

function firstCohort(runtime: Runtime, version: Version): boolean {
  return (
    scheduled(runtime, version) && month(counted(version)) === month(announced)
  )
}

function stages(runtime: Runtime, version: Version): string[] {
  const eol = version.eol ? month(version.eol) : NO_EOL[runtime.policy]
  if (!scheduled(runtime, version)) return [eol, '—', '—']
  return [
    eol,
    month(counted(version), frozenAfterMonths),
    month(counted(version), migratedAfterMonths),
  ]
}

// Stage dates for enforcement, in the `_APP_COMPUTE_RUNTIME_STAGES` format. A
// stage the docs give as a month takes effect on its last day, so "frozen in
// February 2027" can't arrive before the 2 months the docs promise.
function endOfMonth(date: string, add: number): string {
  const [year, m] = date.split('-').map(Number)
  return new Date(Date.UTC(year, m + add, 0)).toISOString().slice(0, 10)
}

// Migration moves a version to a newer one of its runtime that is enabled on
// Cloud and supported for longer: the newest LTS among them, or the newest
// when none is an LTS. Never to an older version, which code written for this
// one may not run on, nor to one that reaches its end of life first (Java 27
// for Java 25): with no such version enabled, there is no replacement yet.
function replacement(runtime: Runtime, version: Version): string | undefined {
  const newer = runtime.versions
    .slice(runtime.versions.indexOf(version) + 1)
    .filter(
      (candidate) =>
        (functions.has(candidate.key) || sites.has(candidate.key)) &&
        !(scheduled(runtime, candidate) && candidate.eol <= data.asOf) &&
        !(candidate.eol && version.eol && candidate.eol <= version.eol),
    )
  const lts = newer.filter((candidate) => candidate.release === 'lts')
  return (lts.length ? lts : newer).at(-1)?.key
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

// Sites build runtimes have their own page, so Sites tables link there.
function sitesHref(runtime: Runtime): string {
  return `/docs/products/sites/runtimes#${runtime.id}`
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
const runtimeById = new Map(
  data.runtimes.map((runtime) => [runtime.id, runtime]),
)

files.set(
  `${PREFIX}summary.md`,
  `The latest version of each runtime on Appwrite Cloud, and the next of its versions to reach end of life, as of ${longMonth(data.asOf)}.\n\n` +
    table(
      ['Runtime', 'Latest on Appwrite Cloud', 'Next end of life'],
      data.runtimes.map((runtime) => {
        const latest = runtime.versions
          .filter(
            (version) => functions.has(version.key) || sites.has(version.key),
          )
          .at(-1)
        const next = runtime.versions
          .filter((version) => version.eol && version.eol > data.asOf)
          .sort((a, b) => a.eol!.localeCompare(b.eol!))[0]
        return [
          link(runtime),
          latest ? label(latest) : 'Not on Cloud',
          next
            ? `${code(next.key)} in ${month(next.eol!)}`
            : runtime.policy === 'none'
              ? 'None'
              : 'Not published',
        ]
      }),
    ),
)

const frameworks: Record<string, Framework> = JSON.parse(
  await readFile(FRAMEWORKS_FILE, 'utf-8'),
)
files.set(
  `${PREFIX}frameworks.md`,
  table(
    ['Framework', 'Default build runtime', 'End of life', 'Also builds on'],
    Object.values(frameworks).map((framework) => {
      const id = framework.buildRuntime.slice(
        0,
        framework.buildRuntime.lastIndexOf('-'),
      )
      const runtime = runtimeById.get(id)
      const version = runtime?.versions.find(
        (entry) => entry.key === framework.buildRuntime,
      )
      if (!runtime || !version)
        throw new Error(
          `Unknown build runtime ${framework.buildRuntime} for ${framework.key}`,
        )
      const others = framework.runtimes
        .map((name) => runtimeById.get(name.toLowerCase()))
        .filter((entry): entry is Runtime => !!entry && entry.id !== id)
      return [
        framework.name,
        label(version).replace(
          code(version.key),
          `[${code(version.key)}](${sitesHref(runtime)})`,
        ),
        stages(runtime, version)[0],
        others.length
          ? others
              .map((other) => `[${other.name}](${sitesHref(other)})`)
              .join(', ')
          : '—',
      ]
    }),
  ),
)

files.set(
  `${PREFIX}cohort.md`,
  `These versions reach their end of life no later than ${longMonth(announced)}, the month Appwrite announced this schedule. They're frozen in ${longMonth(announced, frozenAfterMonths)} and migrated in ${longMonth(announced, migratedAfterMonths)}.\n\n` +
    table(
      ['Runtime', 'Versions', 'Frozen', 'Migrated'],
      data.runtimes.flatMap((runtime) => {
        const versions = runtime.versions.filter((version) =>
          firstCohort(runtime, version),
        )
        if (!versions.length) return []
        const [, frozen, migrated] = stages(runtime, versions[0])
        return [
          [
            link(runtime),
            versions
              .map((version) => version.key.slice(runtime.id.length + 1))
              .join(', '),
            frozen,
            migrated,
          ],
        ]
      }),
    ),
)

files.set(
  `${PREFIX}schedule.md`,
  table(
    ['Runtime', 'Version', ...STAGE_HEAD],
    data.runtimes
      .flatMap((runtime) =>
        runtime.versions
          .filter(
            (version) =>
              scheduled(runtime, version) && !firstCohort(runtime, version),
          )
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

// The Sites runtimes page: each runtime's versions enabled for Sites on Appwrite Cloud.
for (const runtime of data.runtimes) {
  const versions = runtime.versions.filter((version) => sites.has(version.key))
  if (!versions.length) continue
  const source =
    runtime.eolSource &&
    `End-of-life dates: [${runtime.eolSource.label}](${runtime.eolSource.url}).`
  files.set(
    `${PREFIX}sites-${runtime.id}.md`,
    [
      [runtime.note, source].filter(Boolean).join(' '),
      '',
      table(
        ['Version', ...STAGE_HEAD],
        versions.map((version) => [
          label(version),
          ...stages(runtime, version),
        ]),
      ),
    ].join('\n'),
  )
}

// The server enforces app/config/runtime-stages.json; the copy in public/ is
// the same schedule, published at appwrite.io/runtime-stages.json.
const STAGES_FILES = [
  join(APPWRITE_REPO, 'app', 'config', 'runtime-stages.json'),
  join(ROOT, 'public', 'runtime-stages.json'),
]
const schedule: Record<string, Record<string, string>> = {}
for (const runtime of data.runtimes) {
  for (const version of runtime.versions) {
    if (!scheduled(runtime, version)) continue
    const target = replacement(runtime, version)
    schedule[version.key] = {
      deprecatedAt: counted(version),
      frozenAt: endOfMonth(counted(version), frozenAfterMonths),
      migratedAt: endOfMonth(counted(version), migratedAfterMonths),
      ...(target && target !== version.key ? { replacement: target } : {}),
    }
  }
}
for (const file of STAGES_FILES)
  await writeFile(file, `${JSON.stringify(schedule, null, 2)}\n`, 'utf-8')

for (const name of await readdir(PARTIALS_DIR)) {
  if (name.startsWith(PREFIX) && !files.has(name))
    await unlink(join(PARTIALS_DIR, name))
}
for (const [name, content] of files)
  await writeFile(join(PARTIALS_DIR, name), `${content}\n`, 'utf-8')

console.log(`Generated ${files.size} runtime partials`)

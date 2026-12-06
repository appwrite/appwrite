/**
 * Fail when source code opens a native browser dialog: alert(), confirm() or
 * prompt(), bare or via window / globalThis / self.
 *
 * The console has its own modals: ConfirmActionDialog and PromptDialog, plus
 * the useConfirmDialog / usePromptDialog hooks for imperative call sites.
 * Native dialogs cannot be styled or translated and block the page.
 *
 * The rules live in eslint.config.js so editors flag violations too. This
 * script runs only those rules, including in shared UI components excluded
 * from the wider ESLint baseline.
 *
 * Usage:
 *   bun run lint:native-dialogs
 *
 * Exit 1 when violations are found (for CI).
 */
import { join } from 'path'
import { ESLint } from 'eslint'

const ROOT = join(import.meta.dirname, '..')
const EXTENSIONS = '{js,jsx,cjs,mjs,ts,tsx,cts,mts}'
const TARGET_GLOBS = [
  `src/**/*.${EXTENSIONS}`,
  `e2e/**/*.${EXTENSIONS}`,
  `tests/**/*.${EXTENSIONS}`,
  `*.${EXTENSIONS}`,
]
const IGNORED_PREFIXES = [
  'dist/',
  'node_modules/',
  'scripts/',
  'src/components/pages/projects/$projectId/shared/connect-snippets/',
  '.output/',
  '.nitro/',
]
// Any file that does not mention alert, confirm, or prompt (or a unicode escape
// that could spell one) cannot trigger no-restricted-globals/properties.
const CANDIDATE_PATTERN = /\b(?:alert|confirm|prompt)\b|\\u/

export function createNativeDialogLinter() {
  return new ESLint({
    cwd: ROOT,
    // Ignore directives for unrelated rules and enforce the native-dialog ban.
    allowInlineConfig: false,
    errorOnUnmatchedPattern: false,
    overrideConfigFile: join(ROOT, 'eslint.native-dialogs.config.js'),
  })
}

async function collectCandidateFiles(): Promise<{
  scanned: number
  candidates: string[]
}> {
  const files: string[] = []
  for (const pattern of TARGET_GLOBS) {
    for await (const file of new Bun.Glob(pattern).scan({ cwd: ROOT })) {
      if (IGNORED_PREFIXES.some((prefix) => file.startsWith(prefix))) {
        continue
      }
      files.push(file)
    }
  }

  const candidates: string[] = []
  const batchSize = 128
  for (let i = 0; i < files.length; i += batchSize) {
    const batch = files.slice(i, i + batchSize)
    const contents = await Promise.all(
      batch.map((file) => Bun.file(join(ROOT, file)).text()),
    )
    for (let j = 0; j < batch.length; j++) {
      if (CANDIDATE_PATTERN.test(contents[j]!)) {
        candidates.push(batch[j]!)
      }
    }
  }

  return { scanned: files.length, candidates }
}

async function main() {
  const { scanned, candidates } = await collectCandidateFiles()
  if (candidates.length === 0) {
    console.log(`Native dialogs: none found in ${scanned} file(s).`)
    return
  }

  const eslint = createNativeDialogLinter()
  const results = await eslint.lintFiles(candidates)
  const failing = results.filter((result) => result.errorCount > 0)

  if (failing.length > 0) {
    const formatter = await eslint.loadFormatter('stylish')
    console.error(await formatter.format(failing))
    console.error(
      'Replace native dialogs with ConfirmActionDialog / PromptDialog, or the useConfirmDialog / usePromptDialog hooks.',
    )
    process.exit(1)
  }

  console.log(
    `Native dialogs: none found in ${scanned} file(s) (${results.length} checked).`,
  )
}

if (import.meta.main) {
  await main()
}

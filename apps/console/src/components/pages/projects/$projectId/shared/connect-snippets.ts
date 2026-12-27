/**
 * Code samples and install instructions for the Connect dialog.
 *
 * The snippet code lives as real files under ./connect-snippets/, laid out the
 * way each framework's project would be (so files get proper editor syntax
 * highlighting and are easy to review), and is imported as raw text via Vite.
 * Which files a sample shows - and their tab order - is derived from the
 * directory contents, so adding or removing a snippet file is all it takes.
 * Only the generated `.env` entry is built in code, since it embeds the
 * project's endpoint and ID. The snippets directory is excluded from tsc,
 * ESLint, and Prettier - snippet files are content, not app code. Snippet
 * lines are capped at 80 chars (the modal's code panel fits ~86 monospace
 * chars at full width before scrolling horizontally); `bun run lint:snippets`
 * enforces this in CI.
 */
import type { CodeBlockLanguage } from '@/components/global/shared/CodeBlock'
import type { CodeFile } from './connect-install'

export {
  buildConnectSdkPrompt,
  getInstallInstructions,
  type CodeFile,
  type ConnectSdkPromptInput,
  type InstallOption,
} from './connect-install'

const SNIPPET_SOURCES = import.meta.glob('./connect-snippets/**/*', {
  query: '?raw',
  import: 'default',
  eager: true,
}) as Record<string, string>

const EXTENSION_LANGUAGES: Record<string, CodeBlockLanguage> = {
  ts: 'typescript',
  tsx: 'typescript',
  js: 'javascript',
  vue: 'markup',
  svelte: 'markup',
  astro: 'markup',
  yaml: 'yaml',
  json: 'json',
  dart: 'dart',
  py: 'python',
  php: 'php',
  rb: 'ruby',
  cs: 'csharp',
  go: 'go',
  swift: 'swift',
  kt: 'kotlin',
  kts: 'kotlin',
  java: 'java',
  rs: 'rust',
  xcconfig: 'plaintext',
}

function languageForFile(path: string): CodeBlockLanguage | undefined {
  return EXTENSION_LANGUAGES[path.split('.').pop() ?? '']
}

/** Reads a snippet file, substituting `{{NAME}}` template variables. */
function getSnippet(path: string, vars: Record<string, string>): string {
  const code = SNIPPET_SOURCES[`./connect-snippets/${path}`]
  if (code === undefined) {
    throw new Error(`Missing connect snippet file: ${path}`)
  }
  return Object.entries(vars).reduce(
    (acc, [name, value]) => acc.replaceAll(`{{${name}}}`, value),
    code,
  )
}

interface SampleOverride {
  /** Snippet directory under ./connect-snippets/; defaults to the lookup key. */
  dir?: string
  /** Label for the generated env/config entry; defaults to '.env'. */
  envLabel?: string
  /** Highlight language for the generated env/config entry; defaults to 'env'. */
  envLanguage?: CodeBlockLanguage
}

/**
 * Samples resolve by `sdk/framework/using`, then `sdk/framework`, then `sdk` -
 * the first candidate whose snippet directory exists wins, and its file list
 * (and tab order) comes straight from the files on disk. This map only holds
 * the exceptions: directory aliases and custom env-entry labels/languages. An alias is
 * REQUIRED for any key whose directory only contains variant subdirectories
 * (e.g. web/react holds vite/ and cra/) - without one, resolving that key
 * would merge every variant's files into one sample.
 */
const SAMPLE_OVERRIDES: Record<string, SampleOverride> = {
  'web/next': { dir: 'web/next/pages' },
  'web/react': { dir: 'web/react/vite' },
  // Angular CLI builds have no import.meta.env; config lives in environment files.
  'web/angular': {
    envLabel: 'src/environments/environment.ts',
    envLanguage: 'typescript',
  },
  web: { dir: 'web/vanilla' },
  node: { dir: 'node/vanilla' },
  deno: { dir: 'deno/vanilla' },
  bun: { dir: 'bun/vanilla' },
  apple: { envLabel: 'Appwrite.xcconfig' },
  // android/ only holds language variants (kotlin/, java/), so the bare key
  // needs an alias per the rule above.
  android: { dir: 'android/kotlin', envLabel: 'gradle.properties' },
  'android/kotlin': { envLabel: 'gradle.properties' },
  'android/java': { envLabel: 'gradle.properties' },
  flutter: { envLabel: 'env.json', envLanguage: 'json' },
  'python/python': { dir: 'python/vanilla' },
  python: { dir: 'python/vanilla' },
  'php/php': { dir: 'php/vanilla' },
  php: { dir: 'php/vanilla' },
  'ruby/ruby': { dir: 'ruby/vanilla' },
  ruby: { dir: 'ruby/vanilla' },
  'go/go': { dir: 'go/vanilla' },
  go: { dir: 'go/vanilla' },
  'rust/rust': { dir: 'rust/vanilla' },
  rust: { dir: 'rust/vanilla' },
  'dart/dart': { dir: 'dart/vanilla' },
  dart: { dir: 'dart/vanilla' },
  'swift/swift': { dir: 'swift/vanilla', envLabel: '.env or xcconfig' },
  swift: { dir: 'swift/vanilla', envLabel: '.env or xcconfig' },
  'dotnet/dotnet': {
    dir: 'dotnet/vanilla',
    envLabel: '.env or launchSettings',
  },
  dotnet: { dir: 'dotnet/vanilla', envLabel: '.env or launchSettings' },
  'kotlin/kotlin': { dir: 'kotlin/vanilla', envLabel: '.env or env vars' },
  kotlin: { dir: 'kotlin/vanilla', envLabel: '.env or env vars' },
  'java/java': { dir: 'java/vanilla', envLabel: '.env or env vars' },
  java: { dir: 'java/vanilla', envLabel: '.env or env vars' },
  'java/spring': { envLabel: '.env or env vars' },
  'java/quarkus': { envLabel: '.env or env vars' },
  'kotlin/spring': { envLabel: '.env or env vars' },
  'kotlin/ktor': { envLabel: '.env or env vars' },
  'swift/vapor': { envLabel: '.env or env vars' },
  'dotnet/minimal': { envLabel: '.env or launchSettings' },
  'dotnet/controllers': { envLabel: '.env or launchSettings' },
}

/** Script sources tab-order before same-named markup (+page.ts before +page.svelte). */
const EXTENSION_PRIORITY = ['ts', 'tsx', 'js', 'jsx']

/** Splits `path` into [path-without-extension, extension]. */
function splitExtension(path: string): [string, string] {
  const dot = path.lastIndexOf('.')
  return dot > path.lastIndexOf('/') + 1
    ? [path.slice(0, dot), path.slice(dot + 1)]
    : [path, '']
}

/**
 * Project config files first (like the generated env entry, they're one-time
 * setup), then the Appwrite client setup file, then other appwrite-named
 * files, then the rest.
 */
function snippetRank(path: string): number {
  const [stem, extension] = splitExtension(
    path.split('/').pop()?.toLowerCase() ?? '',
  )
  if (stem === 'config' || stem.endsWith('.config')) return 0
  // Build-system config (android/build.gradle.kts) is one-time setup too, but
  // its stem is 'build.gradle', so match on the extension instead.
  if (extension === 'kts' || extension === 'gradle') return 0
  if (stem === 'appwrite') return 1
  return stem.includes('appwrite') ? 2 : 3
}

function extensionWeight(extension: string): number {
  const index = EXTENSION_PRIORITY.indexOf(extension)
  return index === -1 ? EXTENSION_PRIORITY.length : index
}

/** Tab order: setup files first (snippetRank), then alphabetical; script before same-named markup. */
function compareSnippetFiles(a: string, b: string): number {
  const rank = snippetRank(a) - snippetRank(b)
  if (rank !== 0) return rank
  const [aStem, aExtension] = splitExtension(a)
  const [bStem, bExtension] = splitExtension(b)
  if (aStem !== bStem) return aStem < bStem ? -1 : 1
  return (
    extensionWeight(aExtension) - extensionWeight(bExtension) ||
    aExtension.localeCompare(bExtension)
  )
}

/** Ordered snippet files (paths relative to `dir`) found under ./connect-snippets/. */
function snippetFilesIn(dir: string): string[] {
  const prefix = `./connect-snippets/${dir}/`
  return Object.keys(SNIPPET_SOURCES)
    .filter((path) => path.startsWith(prefix))
    .map((path) => path.slice(prefix.length))
    .sort(compareSnippetFiles)
}

/** `KEY=value` lines for the endpoint, project and, in an environment, its ID. */
function envFile(
  prefix: string,
  endpoint: string,
  projectId: string,
  environmentId: string | null,
): string {
  const lines = [
    `${prefix}APPWRITE_ENDPOINT=${endpoint}`,
    `${prefix}APPWRITE_PROJECT_ID=${projectId}`,
  ]
  if (environmentId) {
    lines.push(`${prefix}APPWRITE_ENVIRONMENT_ID=${environmentId}`)
  }
  return lines.join('\n')
}

function getEnvExample(
  sdkId: string,
  runtime: 'client' | 'server',
  frameworkId: string,
  usingId: string,
  endpoint: string,
  projectId: string,
  environmentId: string | null,
): string {
  const isServer = runtime === 'server' || sdkId === 'node' || sdkId === 'deno'
  // Client-side mobile SDKs: each platform has its own config channel, and
  // none of them can read a plain process environment at runtime.
  if (sdkId === 'react-native') {
    // Metro only inlines EXPO_PUBLIC_-prefixed variables.
    return envFile('EXPO_PUBLIC_', endpoint, projectId, environmentId)
  }
  if (sdkId === 'flutter') {
    // Consumed by `flutter run --dart-define-from-file=env.json`.
    const entries = [
      `  "APPWRITE_ENDPOINT": "${endpoint}"`,
      `  "APPWRITE_PROJECT_ID": "${projectId}"`,
    ]
    if (environmentId) {
      entries.push(`  "APPWRITE_ENVIRONMENT_ID": "${environmentId}"`)
    }
    return `{\n${entries.join(',\n')}\n}`
  }
  if (sdkId === 'android') {
    // Read by build.gradle.kts and baked into BuildConfig.
    return envFile('', endpoint, projectId, environmentId)
  }
  if (sdkId === 'apple') {
    // xcconfig treats // as the start of a comment, which would truncate the
    // endpoint to "https:". $() is an empty variable placed BETWEEN the two
    // slashes so the raw text never contains //; it expands to nothing, so
    // the build setting still reads https://host/v1.
    const lines = environmentId
      ? [
          '// Add to the target config, then point the Info.plist keys at',
          '// $(APPWRITE_ENDPOINT), $(APPWRITE_PROJECT_ID) and',
          '// $(APPWRITE_ENVIRONMENT_ID).',
        ]
      : [
          '// Add to the target config, then point both Info.plist keys at',
          '// $(APPWRITE_ENDPOINT) and $(APPWRITE_PROJECT_ID).',
        ]
    lines.push(
      `APPWRITE_ENDPOINT = ${endpoint.replace('//', '/$()/')}`,
      `APPWRITE_PROJECT_ID = ${projectId}`,
    )
    if (environmentId) {
      lines.push(`APPWRITE_ENVIRONMENT_ID = ${environmentId}`)
    }
    return lines.join('\n')
  }
  if (sdkId === 'web' && !isServer) {
    if (frameworkId === 'next') {
      return envFile('NEXT_PUBLIC_', endpoint, projectId, environmentId)
    }
    if (frameworkId === 'react' && usingId === 'cra') {
      return envFile('REACT_APP_', endpoint, projectId, environmentId)
    }
    if (frameworkId === 'sveltekit' || frameworkId === 'astro') {
      return envFile('PUBLIC_', endpoint, projectId, environmentId)
    }
    if (frameworkId === 'angular') {
      const fields = [
        `  appwriteEndpoint: '${endpoint}',`,
        `  appwriteProjectId: '${projectId}',`,
      ]
      if (environmentId) {
        fields.push(`  appwriteEnvironmentId: '${environmentId}',`)
      }
      return `export const environment = {\n${fields.join('\n')}\n}`
    }
    return envFile('VITE_', endpoint, projectId, environmentId)
  }
  return `${envFile('', endpoint, projectId, environmentId)}\nAPPWRITE_API_KEY=your-api-key`
}

/**
 * Names in a snippet that read or set the project, and their environment
 * counterparts: every SDK names its environment setter after its project one,
 * and every snippet names the environment variable after the project's.
 */
const PROJECT_TO_ENVIRONMENT: [string, string][] = [
  ['setProject', 'setEnvironment'],
  ['set_project', 'set_environment'],
  ['SetProject', 'SetEnvironment'],
  ['WithProject', 'WithEnvironment'],
  ['PROJECT_ID', 'ENVIRONMENT_ID'],
  ['ProjectId', 'EnvironmentId'],
  ['_projectId', '_environmentId'],
]

function namesProject(line: string): boolean {
  return PROJECT_TO_ENVIRONMENT.some(([project]) => line.includes(project))
}

function toEnvironment(line: string): string {
  return PROJECT_TO_ENVIRONMENT.reduce(
    (acc, [project, environment]) => acc.replaceAll(project, environment),
    line,
  )
}

/**
 * A snippet pointed at an environment: each line that reads or sets the project
 * is followed by its environment twin, so `.setProject(...)` gains a
 * `.setEnvironment(...)` and an import or config entry gains its own. A chained
 * call's closing `;` moves to the new last link. Gradle's multi-line
 * `buildConfigField(...)` is copied whole.
 */
function withEnvironment(code: string): string {
  const lines = code.split('\n')
  const out: string[] = []
  for (let i = 0; i < lines.length; i++) {
    const line = lines[i]
    if (line.trim() === 'buildConfigField(') {
      let end = i
      while (end < lines.length - 1 && lines[end].trim() !== ')') end++
      const block = lines.slice(i, end + 1)
      out.push(...block)
      if (block.some(namesProject)) out.push(...block.map(toEnvironment))
      i = end
      continue
    }
    if (!namesProject(line)) {
      out.push(line)
      continue
    }
    const trimmed = line.trimEnd()
    const chained =
      line.trimStart().startsWith('.') || line.trimStart().startsWith('->')
    if (chained && trimmed.endsWith(';')) {
      out.push(trimmed.slice(0, -1), toEnvironment(line))
    } else {
      out.push(line, toEnvironment(line))
    }
  }
  return out.join('\n')
}

/**
 * How each SDK language constructs its client: a call to `Client(` after a
 * space or namespace separator (JS/TS, Java, C#, Kotlin, Swift, Dart, Python,
 * PHP), `Client::new` (Rust), `Client.new` (Ruby), `NewClient(` (Go), and
 * Symfony's `Appwrite\Client:` service definition.
 */
const CLIENT_CONSTRUCTORS = [
  ' Client(',
  '\\Client(',
  'Client::new',
  'Client.new',
  'NewClient(',
  'Appwrite\\Client:',
]

/**
 * Index of the first file, in tab order, that creates the Appwrite client -
 * the tab a sample opens on. Falls back to the first tab.
 */
export function getClientFileIndex(files: CodeFile[]): number {
  return Math.max(
    0,
    files.findIndex((file) =>
      CLIENT_CONSTRUCTORS.some((constructor) =>
        file.code.includes(constructor),
      ),
    ),
  )
}

/** Returns file-based code snippets tailored to the selected SDK, framework, variant (using), and package manager. */
export function getCodeFiles(
  sdkId: string,
  frameworkId: string,
  usingId: string,
  runtime: 'client' | 'server',
  endpoint: string,
  projectId: string,
  packageManagerId: string,
  environmentId: string | null = null,
): CodeFile[] {
  const candidates = [
    `${sdkId}/${frameworkId}/${usingId}`,
    `${sdkId}/${frameworkId}`,
    sdkId,
  ]
  for (const key of candidates) {
    const override = SAMPLE_OVERRIDES[key]
    const dir = override?.dir ?? key
    const files = snippetFilesIn(dir)
    if (files.length === 0) continue
    const vars = {
      DENO_SDK_SPECIFIER:
        packageManagerId === 'npm' ? 'npm:node-appwrite' : 'jsr:@appwrite/sdk',
      // Used where a snippet needs the id outside the SDK client, e.g. the
      // capacitor config's appwrite-callback-<id> WebView scheme.
      PROJECT_ID: projectId,
    }
    return [
      {
        label: override?.envLabel ?? '.env',
        code: getEnvExample(
          sdkId,
          runtime,
          frameworkId,
          usingId,
          endpoint,
          projectId,
          environmentId,
        ),
        language: override?.envLanguage ?? 'env',
      },
      ...files.map((file) => {
        const code = getSnippet(`${dir}/${file}`, vars)
        return {
          label: file,
          code: environmentId
            ? withEnvironment(code).replaceAll(
                `appwrite-callback-${projectId}`,
                `appwrite-callback-${projectId}.${environmentId}`,
              )
            : code,
          language: languageForFile(file),
        }
      }),
    ]
  }
  // Unknown SDK - fall back to the vanilla web quick start.
  return getCodeFiles(
    'web',
    'vanilla',
    'vite',
    'client',
    endpoint,
    projectId,
    'npm',
    environmentId,
  )
}

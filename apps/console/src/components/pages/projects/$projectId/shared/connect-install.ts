/**
 * Install steps and the coding agent prompt of the Connect dialog. Apart from
 * the snippet files, so parts of the Console outside the dialog can build the
 * same prompt without loading every snippet.
 */
import type { CodeBlockLanguage } from '@/components/global/shared/CodeBlock'

export interface CodeFile {
  label: string
  code: string
  language?: CodeBlockLanguage
}

export interface InstallOption {
  label: string
  code: string
  language?: CodeBlockLanguage
}

/**
 * Install instructions per SDK; for web/node can filter by package manager.
 * These render in the Connect modal's narrow left column, which fits only
 * ~53 monospace chars at full modal width - keep every code line at 52 or
 * fewer chars or it scrolls horizontally.
 */
export function getInstallInstructions(
  sdkId: string,
  packageManagerId: string,
): { title: string; options: InstallOption[] } {
  switch (sdkId) {
    case 'web': {
      const options: InstallOption[] = [
        { label: 'npm', code: 'npm install appwrite', language: 'bash' },
        { label: 'bun', code: 'bun add appwrite', language: 'bash' },
        { label: 'pnpm', code: 'pnpm add appwrite', language: 'bash' },
        { label: 'yarn', code: 'yarn add appwrite', language: 'bash' },
      ]
      const filtered =
        packageManagerId && packageManagerId !== 'any'
          ? options.filter((o) => o.label === packageManagerId)
          : options
      return { title: 'Install the Web SDK', options: filtered }
    }
    case 'node': {
      const options: InstallOption[] = [
        { label: 'npm', code: 'npm install node-appwrite', language: 'bash' },
        { label: 'bun', code: 'bun add node-appwrite', language: 'bash' },
        { label: 'pnpm', code: 'pnpm add node-appwrite', language: 'bash' },
        { label: 'yarn', code: 'yarn add node-appwrite', language: 'bash' },
      ]
      const filtered =
        packageManagerId && packageManagerId !== 'any'
          ? options.filter((o) => o.label === packageManagerId)
          : options
      return { title: 'Install the Node.js SDK', options: filtered }
    }
    case 'bun': {
      const options: InstallOption[] = [
        { label: 'npm', code: 'npm install node-appwrite', language: 'bash' },
        { label: 'bun', code: 'bun add node-appwrite', language: 'bash' },
        { label: 'pnpm', code: 'pnpm add node-appwrite', language: 'bash' },
        { label: 'yarn', code: 'yarn add node-appwrite', language: 'bash' },
      ]
      const filtered =
        packageManagerId && packageManagerId !== 'any'
          ? options.filter((o) => o.label === packageManagerId)
          : options
      return { title: 'Install the Bun SDK', options: filtered }
    }
    case 'deno': {
      const options: InstallOption[] = [
        {
          label: 'jsr',
          code: 'deno add jsr:@appwrite/sdk',
          language: 'bash',
        },
        {
          label: 'npm',
          code: 'deno add npm:node-appwrite',
          language: 'bash',
        },
      ]
      const filtered =
        packageManagerId && packageManagerId !== 'any'
          ? options.filter((o) => o.label === packageManagerId)
          : options
      return { title: 'Install the Deno SDK', options: filtered }
    }
    case 'flutter':
      return {
        title: 'Install the Flutter SDK',
        options: [
          {
            label: '1. Add to pubspec.yaml',
            code: 'dependencies:\n  appwrite: ^29.0.0',
            language: 'plaintext',
          },
          {
            label: '2. Install packages',
            code: 'flutter pub get',
            language: 'bash',
          },
        ],
      }
    case 'apple':
      return {
        title: 'Install the Apple SDK',
        options: [
          {
            label: 'Xcode (Swift Package Manager)',
            code: 'File → Add Package Dependencies\nhttps://github.com/appwrite/sdk-for-apple',
            language: 'plaintext',
          },
          {
            label: 'Package.swift',
            code: '.package(\n  url: "https://github.com/appwrite/sdk-for-apple",\n  from: "22.0.0"\n)',
            language: 'swift',
          },
        ],
      }
    case 'android':
      return {
        title: 'Install the Android SDK',
        options: [
          {
            label: '1. Add to build.gradle.kts (module)',
            code: 'implementation("io.appwrite:sdk-for-android:32.0.0")',
            language: 'kotlin',
          },
          {
            label: '2. Sync project',
            code: 'Sync your Gradle project in Android Studio.',
            language: 'plaintext',
          },
        ],
      }
    case 'react-native': {
      const options: InstallOption[] = [
        {
          label: 'npm',
          code: 'npm install react-native-appwrite',
          language: 'bash',
        },
        {
          label: 'bun',
          code: 'bun add react-native-appwrite',
          language: 'bash',
        },
        {
          label: 'pnpm',
          code: 'pnpm add react-native-appwrite',
          language: 'bash',
        },
        {
          label: 'yarn',
          code: 'yarn add react-native-appwrite',
          language: 'bash',
        },
      ]
      const filtered =
        packageManagerId && packageManagerId !== 'any'
          ? options.filter((o) => o.label === packageManagerId)
          : options
      return { title: 'Install the React Native SDK', options: filtered }
    }
    case 'python':
      return {
        title: 'Install the Python SDK',
        options: [
          { label: 'pip', code: 'pip install appwrite', language: 'bash' },
        ],
      }
    case 'dart':
      return {
        title: 'Install the Dart SDK',
        options: [
          {
            label: 'Add to pubspec.yaml',
            code: 'dependencies:\n  dart_appwrite: ^32.0.0',
            language: 'plaintext',
          },
          { label: 'Install', code: 'dart pub get', language: 'bash' },
        ],
      }
    case 'php':
      return {
        title: 'Install the PHP SDK',
        options: [
          {
            label: 'Composer',
            code: 'composer require appwrite/appwrite',
            language: 'bash',
          },
        ],
      }
    case 'ruby':
      return {
        title: 'Install the Ruby SDK',
        options: [
          { label: 'Gem', code: 'gem install appwrite', language: 'bash' },
        ],
      }
    case 'dotnet':
      return {
        title: 'Install the .NET SDK',
        options: [
          {
            label: 'NuGet',
            code: 'dotnet add package Appwrite',
            language: 'bash',
          },
        ],
      }
    case 'go':
      return {
        title: 'Install the Go SDK',
        options: [
          {
            label: 'go get',
            code: 'go get github.com/appwrite/sdk-for-go',
            language: 'bash',
          },
        ],
      }
    case 'java':
      return {
        title: 'Install the Java SDK',
        options: [
          {
            label: 'Gradle (build.gradle.kts)',
            code: 'implementation("io.appwrite:sdk-for-kotlin:25.0.0")\nimplementation("com.google.code.gson:gson:2.15.0")',
            language: 'kotlin',
          },
          {
            label: 'Maven (pom.xml)',
            code: '<dependency>\n  <groupId>io.appwrite</groupId>\n  <artifactId>sdk-for-kotlin</artifactId>\n  <version>25.0.0</version>\n</dependency>\n<dependency>\n  <groupId>com.google.code.gson</groupId>\n  <artifactId>gson</artifactId>\n  <version>2.15.0</version>\n</dependency>',
            language: 'markup',
          },
        ],
      }
    case 'rust':
      return {
        title: 'Install the Rust SDK',
        options: [
          {
            label: 'cargo',
            // The samples run on tokio and build JSON with serde_json.
            code: 'cargo add appwrite serde_json\ncargo add tokio --features full',
            language: 'bash',
          },
        ],
      }
    case 'swift':
      return {
        title: 'Install the Swift SDK',
        options: [
          {
            label: 'Package.swift',
            code: '.package(\n  url: "https://github.com/appwrite/sdk-for-swift",\n  from: "24.0.0"\n)',
            language: 'swift',
          },
        ],
      }
    case 'kotlin':
      return {
        title: 'Install the Kotlin SDK',
        options: [
          {
            label: 'Add to build.gradle.kts',
            code: 'implementation("io.appwrite:sdk-for-kotlin:25.0.0")\nimplementation("com.google.code.gson:gson:2.15.0")',
            language: 'kotlin',
          },
        ],
      }
    default:
      return getInstallInstructions('web', 'npm')
  }
}

function markdownFenceLanguage(
  language: CodeBlockLanguage | undefined,
  fileLabel: string,
): string {
  if (!language || language === 'plaintext') {
    const ext = fileLabel.split('.').pop()?.toLowerCase()
    if (ext && ext !== fileLabel.toLowerCase()) return ext
    return ''
  }
  if (language === 'markup') {
    const ext = fileLabel.split('.').pop()?.toLowerCase()
    if (ext === 'svelte' || ext === 'vue' || ext === 'html' || ext === 'xml') {
      return ext
    }
    return 'html'
  }
  if (language === 'node' || language === 'deno' || language === 'bun') {
    return 'javascript'
  }
  if (language === 'dotnet') return 'csharp'
  return language
}

export type ConnectSdkPromptInput = {
  projectId: string
  environmentId?: string | null
  projectName?: string
  endpoint: string
  sdkLabel: string
  /** Left out for a tool, which is neither. */
  runtime?: 'client' | 'server'
  frameworkLabel?: string
  usingLabel?: string
  packageManagerLabel?: string
  installTitle?: string
  installOptions: InstallOption[]
  codeFiles: CodeFile[]
  /** Replaces the opening lines, for a prompt that does more than connect. */
  intro?: string[]
  /** More lines of the project list, such as the model to call. */
  details?: string[]
  /** Heading of the code files, when they are not files of the project. */
  filesTitle?: string
  /** More notes, before the general ones. */
  notes?: string[]
}

/** Markdown handoff for coding agents from the Connect SDK tab. */
export function buildConnectSdkPrompt(input: ConnectSdkPromptInput): string {
  const lines: string[] = [
    ...(input.intro ?? [
      'Connect this app to Appwrite using the SDK setup below.',
      'Apply the install step and create each file with the exact contents shown.',
    ]),
    '',
    '## Project',
    '',
    `- Project ID: \`${input.projectId}\``,
  ]

  if (input.environmentId) {
    lines.push(`- Environment ID: \`${input.environmentId}\``)
  }

  if (input.projectName?.trim()) {
    lines.push(`- Project name: ${input.projectName.trim()}`)
  }

  lines.push(
    `- Endpoint: \`${input.endpoint}\``,
    input.runtime
      ? `- SDK / Platform: ${input.sdkLabel} (${input.runtime})`
      : `- SDK / Platform: ${input.sdkLabel}`,
  )

  if (input.frameworkLabel) {
    lines.push(`- Framework: ${input.frameworkLabel}`)
  }
  if (input.usingLabel) {
    lines.push(`- Using: ${input.usingLabel}`)
  }
  if (input.packageManagerLabel) {
    lines.push(`- Package manager: ${input.packageManagerLabel}`)
  }

  lines.push(...(input.details ?? []))

  if (input.installTitle && input.installOptions.length > 0) {
    lines.push('', `## ${input.installTitle}`, '')
  } else {
    lines.push('')
  }

  for (const option of input.installOptions) {
    const fence = markdownFenceLanguage(option.language, option.label)
    if (input.installOptions.length > 1) {
      lines.push(`### ${option.label}`, '')
    }
    lines.push(`\`\`\`${fence}`, option.code.trimEnd(), '```', '')
  }

  if (input.codeFiles.length > 0) {
    lines.push(`## ${input.filesTitle ?? 'Project files'}`, '')
    for (const file of input.codeFiles) {
      const fence = markdownFenceLanguage(file.language, file.label)
      lines.push(`### \`${file.label}\``, '', `\`\`\`${fence}`, file.code.trimEnd(), '```', '')
    }
  }

  lines.push('## Notes', '', ...(input.notes ?? []))
  if (input.runtime === 'server') {
    lines.push(
      '- Server and backend code need an Appwrite API key with the right scopes. Create one in the project console and keep it secret (do not commit it).',
    )
  }
  if (input.installOptions.length > 0) {
    lines.push(
      '- Prefer the latest Appwrite SDK release when installing packages.',
    )
  }
  lines.push('- Docs: https://appwrite.io/docs')

  return lines.join('\n').trimEnd() + '\n'
}

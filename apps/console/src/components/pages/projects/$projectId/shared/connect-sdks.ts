/**
 * SDKs the Connect dialog and onboarding offer: client platforms, server
 * SDKs, their frameworks, variants and package managers, and the state of
 * one choice. Snippets for each live in connect-snippets.ts.
 */

import { useEffect, useState } from 'react'

/**
 * Client platforms shown in the first dropdown –
 * [docs](https://appwrite.io/docs/sdks#client). Ionic, Capacitor, and Tauri
 * build on web tech, so they resolve to the Web SDK under the hood (`sdkId`,
 * which drives snippets, install steps, and analytics) and register as a Web
 * platform in the console; the other entries are Appwrite SDKs of their own.
 */
export const CLIENT_PLATFORM_OPTIONS: {
  id: string
  label: string
  /** Underlying SDK when it differs from the platform id. */
  sdkId?: string
}[] = [
  { id: 'web', label: 'Web' },
  { id: 'flutter', label: 'Flutter' },
  { id: 'react-native', label: 'React Native' },
  { id: 'ionic', label: 'Ionic', sdkId: 'web' },
  { id: 'capacitor', label: 'Capacitor', sdkId: 'web' },
  { id: 'tauri', label: 'Tauri', sdkId: 'web' },
  { id: 'apple', label: 'Apple' },
  { id: 'android', label: 'Android' },
]

/** True for ids selectable in the platform dropdown (client or server). */
export function isKnownPlatform(id: string): boolean {
  return (
    CLIENT_PLATFORM_OPTIONS.some((o) => o.id === id) ||
    SERVER_SDK_OPTIONS.some((o) => o.id === id)
  )
}

/** Server SDKs – [docs](https://appwrite.io/docs/sdks#server) */
export const SERVER_SDK_OPTIONS: {
  id: string
  platform: string
  label: string
}[] = [
  { id: 'node', platform: 'web', label: 'Node.js' },
  { id: 'deno', platform: 'web', label: 'Deno' },
  { id: 'bun', platform: 'web', label: 'Bun' },
  { id: 'go', platform: 'web', label: 'Go' },
  { id: 'python', platform: 'web', label: 'Python' },
  { id: 'php', platform: 'web', label: 'PHP' },
  { id: 'ruby', platform: 'web', label: 'Ruby' },
  { id: 'dart', platform: 'web', label: 'Dart' },
  { id: 'swift', platform: 'apple', label: 'Swift' },
  { id: 'dotnet', platform: 'web', label: '.NET' },
  { id: 'kotlin', platform: 'android', label: 'Kotlin' },
  { id: 'java', platform: 'web', label: 'Java' },
  { id: 'rust', platform: 'web', label: 'Rust' },
]

/** Framework options per platform (id + label). Aligned with https://appwrite.io/docs/quick-starts */
export const FRAMEWORK_OPTIONS: Record<
  string,
  { id: string; label: string; icon?: string }[]
> = {
  web: [
    { id: 'tanstack', label: 'TanStack Start' },
    { id: 'next', label: 'Next.js' },
    { id: 'react', label: 'React' },
    { id: 'sveltekit', label: 'SvelteKit' },
    { id: 'svelte', label: 'Svelte' },
    { id: 'nuxt', label: 'Nuxt' },
    { id: 'vue', label: 'Vue.js' },
    { id: 'analog', label: 'Analog' },
    { id: 'angular', label: 'Angular' },
    { id: 'solidstart', label: 'SolidStart' },
    { id: 'solid', label: 'Solid' },
    { id: 'astro', label: 'Astro' },
    { id: 'vanilla', label: 'Vanilla' },
  ],
  node: [
    { id: 'hono', label: 'Hono' },
    { id: 'fastify', label: 'Fastify' },
    { id: 'nestjs', label: 'NestJS' },
    { id: 'express', label: 'Express' },
    { id: 'koa', label: 'Koa' },
    { id: 'vanilla', label: 'Vanilla' },
  ],
  bun: [
    { id: 'hono', label: 'Hono' },
    { id: 'elysia', label: 'ElysiaJS' },
    { id: 'vanilla', label: 'Vanilla' },
  ],
  // Single-framework platforms keep their snippet-specific id (for the code
  // lookups) but read "Vanilla" when the framework would otherwise just
  // repeat the platform name.
  flutter: [{ id: 'flutter', label: 'Vanilla' }],
  'react-native': [{ id: 'expo', label: 'Vanilla', icon: 'react-native' }],
  ionic: [{ id: 'ionic', label: 'Vanilla' }],
  capacitor: [{ id: 'capacitor', label: 'Vanilla' }],
  tauri: [{ id: 'tauri', label: 'Vanilla' }],
  // Android and Apple render these as a "Language" dropdown.
  apple: [{ id: 'swift', label: 'Swift' }],
  android: [
    { id: 'kotlin', label: 'Kotlin' },
    { id: 'java', label: 'Java' },
  ],
  python: [
    { id: 'fastapi', label: 'FastAPI' },
    { id: 'django', label: 'Django' },
    { id: 'flask', label: 'Flask' },
    { id: 'python', label: 'Vanilla' },
  ],
  dart: [
    { id: 'serverpod', label: 'Serverpod' },
    { id: 'frog', label: 'Dart Frog' },
    { id: 'dart', label: 'Vanilla' },
  ],
  php: [
    { id: 'laravel', label: 'Laravel' },
    { id: 'symfony', label: 'Symfony' },
    { id: 'php', label: 'Vanilla' },
  ],
  ruby: [
    { id: 'rails', label: 'Rails' },
    { id: 'ruby', label: 'Vanilla' },
  ],
  dotnet: [
    { id: 'minimal', label: 'Minimal API' },
    { id: 'controllers', label: 'Controllers' },
    { id: 'dotnet', label: 'Vanilla' },
  ],
  go: [
    { id: 'gin', label: 'Gin' },
    { id: 'echo', label: 'Echo' },
    { id: 'fiber', label: 'Fiber' },
    { id: 'go', label: 'Vanilla' },
  ],
  java: [
    { id: 'spring', label: 'Spring Boot' },
    { id: 'quarkus', label: 'Quarkus' },
    { id: 'java', label: 'Vanilla' },
  ],
  rust: [
    { id: 'axum', label: 'Axum' },
    { id: 'actix', label: 'Actix Web' },
    { id: 'rust', label: 'Vanilla' },
  ],
  swift: [
    { id: 'vapor', label: 'Vapor' },
    { id: 'swift', label: 'Vanilla' },
  ],
  kotlin: [
    { id: 'ktor', label: 'Ktor' },
    { id: 'spring', label: 'Spring Boot' },
    { id: 'kotlin', label: 'Vanilla' },
  ],
  deno: [
    { id: 'hono', label: 'Hono' },
    { id: 'fresh', label: 'Fresh' },
    { id: 'vanilla', label: 'Vanilla' },
  ],
}

/**
 * "Using" variants per framework (e.g. React: Vite vs CRA; Next: App Router
 * vs Pages Router). Single-entry lists render as a disabled select showing
 * the implied tooling. Keyed by framework id, so the shared 'vanilla' id
 * (used by web, node, bun, deno) cannot declare one here.
 */
export const USING_OPTIONS: Record<string, { id: string; label: string }[]> = {
  react: [
    { id: 'vite', label: 'Vite' },
    { id: 'cra', label: 'Create React App' },
  ],
  next: [
    { id: 'app', label: 'App Router' },
    { id: 'pages', label: 'Pages Router' },
  ],
  tanstack: [{ id: 'vite', label: 'Vite' }],
  sveltekit: [{ id: 'vite', label: 'Vite' }],
  svelte: [{ id: 'vite', label: 'Vite' }],
  nuxt: [{ id: 'vite', label: 'Vite' }],
  vue: [{ id: 'vite', label: 'Vite' }],
  analog: [{ id: 'vite', label: 'Vite' }],
  angular: [{ id: 'cli', label: 'Angular CLI' }],
  solidstart: [{ id: 'vite', label: 'Vite' }],
  solid: [{ id: 'vite', label: 'Vite' }],
  astro: [{ id: 'vite', label: 'Vite' }],
  ionic: [{ id: 'vite', label: 'Ionic React' }],
  capacitor: [{ id: 'vite', label: 'Vite' }],
  tauri: [{ id: 'vite', label: 'Vite' }],
}

/** Package manager options per SDK; null = not applicable (use all in install). */
export const PACKAGE_MANAGER_OPTIONS: Record<
  string,
  { id: string; label: string }[] | null
> = {
  web: [
    { id: 'npm', label: 'npm' },
    { id: 'bun', label: 'bun' },
    { id: 'pnpm', label: 'pnpm' },
    { id: 'yarn', label: 'yarn' },
  ],
  node: [
    { id: 'npm', label: 'npm' },
    { id: 'bun', label: 'bun' },
    { id: 'pnpm', label: 'pnpm' },
    { id: 'yarn', label: 'yarn' },
  ],
  bun: [
    { id: 'npm', label: 'npm' },
    { id: 'bun', label: 'bun' },
    { id: 'pnpm', label: 'pnpm' },
    { id: 'yarn', label: 'yarn' },
  ],
  'react-native': [
    { id: 'npm', label: 'npm' },
    { id: 'bun', label: 'bun' },
    { id: 'pnpm', label: 'pnpm' },
    { id: 'yarn', label: 'yarn' },
  ],
  deno: [
    { id: 'jsr', label: 'jsr' },
    { id: 'npm', label: 'npm' },
  ],
  flutter: [{ id: 'pub', label: 'pub' }],
  python: [{ id: 'pip', label: 'pip' }],
  dart: [{ id: 'pub', label: 'pub' }],
  php: [{ id: 'composer', label: 'Composer' }],
  ruby: [{ id: 'gem', label: 'gem' }],
  dotnet: [{ id: 'nuget', label: 'NuGet' }],
  go: [{ id: 'go', label: 'go get' }],
  apple: [{ id: 'spm', label: 'Swift Package Manager' }],
  swift: [{ id: 'spm', label: 'Swift Package Manager' }],
  android: [{ id: 'gradle', label: 'Gradle' }],
  kotlin: [{ id: 'gradle', label: 'Gradle' }],
  rust: [{ id: 'cargo', label: 'cargo' }],
  // Java intentionally has no single manager: Gradle and Maven are both
  // shown in the install instructions.
  java: null,
}

/** SDK choice shared by the Connect dialog and onboarding's SDK path. */
export function useConnectSdkSelection(initialPlatform: string = 'web') {
  const [platformId, setPlatformId] = useState(() =>
    isKnownPlatform(initialPlatform) ? initialPlatform : 'web',
  )
  const [frameworkId, setFrameworkId] = useState('vanilla')
  const [usingId, setUsingId] = useState('vite')
  const [packageManagerId, setPackageManagerId] = useState('npm')

  // The platform resolves to a real SDK (Ionic/Capacitor/Tauri use the Web
  // SDK); snippets, install steps, and analytics all key off the SDK id.
  const sdkId =
    CLIENT_PLATFORM_OPTIONS.find((o) => o.id === platformId)?.sdkId ??
    platformId

  const frameworkOptions =
    FRAMEWORK_OPTIONS[platformId] ?? FRAMEWORK_OPTIONS.web
  // Android and Apple pick a language (Kotlin, Swift), not a framework.
  const isLanguagePlatform = platformId === 'android' || platformId === 'apple'
  const usingVariants = USING_OPTIONS[frameworkId]
  const packageManagers = PACKAGE_MANAGER_OPTIONS[sdkId]
  const isServer = SERVER_SDK_OPTIONS.some((o) => o.id === sdkId)
  const runtime = isServer ? ('server' as const) : ('client' as const)

  useEffect(() => {
    const nextFrameworks =
      FRAMEWORK_OPTIONS[platformId] ?? FRAMEWORK_OPTIONS.web
    setFrameworkId(nextFrameworks[0]?.id ?? 'vanilla')
  }, [platformId])

  useEffect(() => {
    setUsingId((prev) => {
      const variants = USING_OPTIONS[frameworkId]
      return variants?.some((v) => v.id === prev)
        ? prev
        : (variants?.[0]?.id ?? 'vite')
    })
  }, [frameworkId])

  useEffect(() => {
    setPackageManagerId(PACKAGE_MANAGER_OPTIONS[sdkId]?.[0]?.id ?? 'npm')
  }, [sdkId])

  // Label by platform, not SDK: "Ionic", not "Web".
  const sdkLabel =
    [...CLIENT_PLATFORM_OPTIONS, ...SERVER_SDK_OPTIONS].find(
      (o) => o.id === platformId,
    )?.label ?? platformId

  return {
    platformId,
    setPlatformId,
    sdkId,
    sdkLabel,
    frameworkId,
    setFrameworkId,
    usingId,
    setUsingId,
    packageManagerId,
    setPackageManagerId,
    frameworkOptions,
    isLanguagePlatform,
    usingVariants,
    packageManagers,
    isServer,
    runtime,
  }
}

export type ConnectSdkSelection = ReturnType<typeof useConnectSdkSelection>

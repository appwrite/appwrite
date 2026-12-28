

export const COVER_VERSION_DEFAULTS = {
  eyebrow: 'Release',
  version: '1.9.6',
  title: "What's new",
} as const

export type CoverVersionNumberFields = {
  version: string
  eyebrow?: string
}

export type CoverVersionTitleFields = CoverVersionNumberFields & {
  title: string
}

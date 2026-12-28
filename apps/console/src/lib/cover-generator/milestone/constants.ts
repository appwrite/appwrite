

export const COVER_MILESTONE_DEFAULTS = {
  eyebrow: 'Milestone',
  stat: '100K',
  statLabel: 'developers',
  title: 'Thank you for building with us',
  subtitle: 'And we are just getting started.',
} as const

export type CoverMilestoneFields = {
  stat: string
  statLabel?: string
  title: string
  subtitle?: string
  eyebrow?: string
}

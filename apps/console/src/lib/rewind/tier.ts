import { getTenure } from './products'
import type { RewindData, RewindTierId, RewindTone } from './types'

export const TIERS: Record<RewindTierId, { label: string; tone: RewindTone }> =
  {
    founder: { label: 'Founder', tone: 'gold' },
    vip: { label: 'VIP', tone: 'platinum' },
    builder: { label: 'Builder', tone: 'ink' },
    blueprint: { label: '2027 Blueprint', tone: 'blueprint' },
  }

/** Any one of these is enough. */
function isVip(data: RewindData): boolean {
  const { project, ships } = data
  const deployments = ships.days.reduce((sum, day) => sum + day.total, 0)
  const requests = project?.days.reduce((sum, day) => sum + day.total, 0) ?? 0
  return (
    // Covers everyone from the 2022 private beta.
    getTenure(data).years >= 3 ||
    data.isPaid ||
    deployments >= 20 ||
    requests >= 100_000 ||
    (project?.products.length ?? 0) >= 3 ||
    (project?.users ?? 0) >= 1000 ||
    (data.agent !== null && requests > 0)
  )
}

export function resolveTier(data: RewindData): RewindTierId {
  // Only a verified @appwrite.io address counts as the team.
  if (data.isTeam) return 'founder'
  if (isVip(data)) return 'vip'
  return data.project ? 'builder' : 'blueprint'
}

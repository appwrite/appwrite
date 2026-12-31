import { VideoOutput } from '@appwrite.io/console'
import { useConsoleProfile } from '@/hooks/use-console-profile'
import { canSeeVideoDrmProviders } from '@/lib/console-access-checks'
import { useT } from '@/lib/i18n/translate'
import {
  useOrganizationScopes,
  useProject,
  useVideoDrmProviders,
} from '@/lib/react-query/hooks'
import {
  getLicensingVideoDrmSystems,
  getProtectedOutputIssue,
  getVideoEncryption,
  VIDEO_DRM_SYSTEM_LABELS,
  type ProtectedOutputIssue,
} from '@/lib/videos/drm'
import type { OutputDisabledReasons } from './RenditionOptions'

/**
 * What a protected video can be packaged as, from the project's DRM providers.
 * The providers are null when the person cannot read them: then only HLS is
 * known to be refused, and the API decides the rest.
 */
export function useProtectedOutputs(projectId: string, isProtected: boolean) {
  const t = useT()
  const { project } = useProject(projectId)
  const { features } = useConsoleProfile()
  const { access } = useOrganizationScopes(project?.teamId)
  const canRead = canSeeVideoDrmProviders(access, features)
  const { data } = useVideoDrmProviders(projectId, {
    enabled: isProtected && canRead,
  })
  const providers = canRead && data ? data.providers : null

  const issueFor = (output: VideoOutput): ProtectedOutputIssue | null =>
    isProtected ? getProtectedOutputIssue(output, providers) : null

  const disabledReasons: OutputDisabledReasons = {}
  if (isProtected) {
    for (const output of [
      VideoOutput.Hls,
      VideoOutput.Cmaf,
      VideoOutput.Dash,
    ]) {
      const issue = issueFor(output)
      if (issue === 'unsupported') {
        disabledReasons[output] = t(
          "Protected videos can't use HLS. CMAF plays in HLS players too.",
        )
      } else if (issue === 'unlicensed') {
        disabledReasons[output] = t(
          'No enabled DRM provider licenses this output yet.',
        )
      }
    }
  }

  /** "Encrypted with cbcs. Licensed for Widevine, FairPlay." for a protected output. */
  const summaryFor = (output: VideoOutput): string | undefined => {
    if (!isProtected) return undefined
    const encryption = getVideoEncryption(output)
    if (!encryption) return undefined
    const licensing = getLicensingVideoDrmSystems(output, providers)
    const encrypted = t('Encrypted with {scheme}.').replace(
      '{scheme}',
      encryption,
    )
    if (!licensing || licensing.length === 0) return encrypted
    const names = licensing
      .map((system) => VIDEO_DRM_SYSTEM_LABELS[system])
      .join(', ')
    return `${encrypted} ${t('Licensed for {systems}.').replace('{systems}', names)}`
  }

  return { providers, issueFor, disabledReasons, summaryFor }
}

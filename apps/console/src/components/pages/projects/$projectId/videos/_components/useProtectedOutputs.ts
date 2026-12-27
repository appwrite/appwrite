import { VideoOutput } from '@appwrite.io/console'
import { useConsoleProfile } from '@/hooks/use-console-profile'
import { canSeeVideoProviders } from '@/lib/console-access-checks'
import { useT } from '@/lib/i18n/translate'
import {
  useOrganizationScopes,
  useProject,
  useVideoProviders,
} from '@/lib/react-query/hooks'
import {
  getLicensingProviderTypes,
  getProtectedOutputIssue,
  getVideoEncryption,
  VIDEO_PROVIDER_LABELS,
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
  const canRead = canSeeVideoProviders(access, features)
  const { data } = useVideoProviders(projectId, {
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

  /** "Encrypted with cbcs. Licensed by Widevine, Clear Key." for a protected output. */
  const summaryFor = (output: VideoOutput): string | undefined => {
    if (!isProtected) return undefined
    const encryption = getVideoEncryption(output)
    if (!encryption) return undefined
    const licensing = getLicensingProviderTypes(output, providers)
    const encrypted = t('Encrypted with {scheme}.').replace(
      '{scheme}',
      encryption,
    )
    if (!licensing || licensing.length === 0) return encrypted
    const names = licensing
      .map((type) => VIDEO_PROVIDER_LABELS[type])
      .join(', ')
    return `${encrypted} ${t('Licensed by {providers}.').replace('{providers}', names)}`
  }

  return { providers, issueFor, disabledReasons, summaryFor }
}

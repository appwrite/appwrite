import type { Tab } from '../../shared/ServiceHeader'

export function getVideosServiceTabs(
  projectId: string,
  options: { showProviders?: boolean } = {},
): Tab[] {
  const tabs: Tab[] = [
    {
      id: 'videos',
      label: 'Videos',
      to: '/projects/$projectId/videos',
      params: { projectId },
    },
    {
      id: 'profiles',
      label: 'Encoding profiles',
      to: '/projects/$projectId/videos/profiles',
      params: { projectId },
    },
  ]
  if (options.showProviders) {
    tabs.push({
      id: 'providers',
      label: 'DRM providers',
      to: '/projects/$projectId/videos/providers',
      params: { projectId },
    })
  }
  return tabs
}

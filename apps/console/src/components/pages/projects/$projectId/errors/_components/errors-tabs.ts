import type { Tab } from '../../shared/ServiceHeader'

/** The Issues and Releases tabs, shared by both pages of the section. */
export function errorsTabs(
  t: (text: string) => string,
  projectId: string,
): Tab[] {
  return [
    {
      id: 'issues',
      label: t('Issues'),
      to: '/projects/$projectId/errors',
      params: { projectId },
    },
    {
      id: 'releases',
      label: t('Releases'),
      to: '/projects/$projectId/errors/releases',
      params: { projectId },
    },
  ]
}

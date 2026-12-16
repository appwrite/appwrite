import type { Tab } from '../../shared/ServiceHeader'

export type GatewayServiceTabId =
  | 'providers'
  | 'data-policy'
  | 'guardrails'
  | 'router'

/** Tabs of the Gateway service pages. Labels are English source copy; translate at render. */
export function getGatewayServiceTabs(projectId: string): Tab[] {
  return [
    {
      id: 'providers',
      label: 'Providers',
      to: '/projects/$projectId/gateway',
      params: { projectId },
    },
    {
      id: 'data-policy',
      label: 'Data policy',
      to: '/projects/$projectId/gateway/data-policy',
      params: { projectId },
    },
    {
      id: 'guardrails',
      label: 'Guardrails',
      to: '/projects/$projectId/gateway/guardrails',
      params: { projectId },
    },
    {
      id: 'router',
      label: 'Router',
      to: '/projects/$projectId/gateway/router',
      params: { projectId },
    },
  ]
}

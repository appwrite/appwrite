import { Analytics, Client, Tracking } from '@appwrite.io/console'

export function createAppwriteAnalyticsTracker(
  endpoint: string,
  projectId: string,
  propertyId: string,
): Tracking {
  // Omitted credentials keep the Console session (cookies and the
  // localStorage cookieFallback) from being sent to the analytics project.
  const client = new Client()
    .setEndpoint(endpoint)
    .setProject(projectId)
    .setCredentials('omit')
  return new Tracking(new Analytics(client), propertyId)
}

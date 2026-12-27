import { afterAll, describe, expect, mock, test } from 'bun:test'
import * as actualSdk from '@/lib/appwrite/sdk'
import { createConsoleProject } from '@/lib/appwrite/console-projects'

/**
 * The Console creates the project and nothing else: the developer adds each
 * platform, so no origin reaches the client API until they choose one.
 */
describe('createConsoleProject', () => {
  // Copy the real module now: the namespace import is live and points at the mock once it is set.
  const realSdk = { ...actualSdk }

  afterAll(() => {
    mock.module('@/lib/appwrite/sdk', () => realSdk)
  })

  function mockSdk() {
    const projectCalls: string[] = []

    mock.module('@/lib/appwrite/sdk', () => ({
      ...actualSdk,
      sdk: {
        forConsole: {
          organization: () => ({
            createProject: async ({
              projectId,
              name,
            }: {
              projectId: string
              name: string
            }) => ({ $id: projectId, name, region: 'default' }),
          }),
        },
        forProject: () => {
          projectCalls.push('forProject')
          return { project: {} }
        },
      },
    }))

    return projectCalls
  }

  test('creates the project without adding a platform', async () => {
    const projectCalls = mockSdk()

    const project = await createConsoleProject({
      projectId: 'proj0000000000000000001',
      name: 'Launch',
      teamId: 'org00000000000000000001',
    })

    expect(project.$id).toBe('proj0000000000000000001')
    expect(projectCalls).toHaveLength(0)
  })
})

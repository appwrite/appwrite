import { describe, expect, test } from 'bun:test'
import {
  buildOnboardingFirstRequest,
  getOnboardingInstallOverride,
  ONBOARDING_API_KEY_PLACEHOLDER,
} from '../../src/lib/onboarding/first-request'

const PROJECT = {
  endpoint: 'https://fra.cloud.appwrite.io/v1/',
  projectId: 'project1',
}

const CLIENT_SDKS = ['web', 'react-native', 'flutter', 'apple', 'android']
const SERVER_SDKS = [
  'node',
  'bun',
  'deno',
  'python',
  'php',
  'ruby',
  'go',
  'dotnet',
  'dart',
  'kotlin',
  'java',
  'swift',
  'rust',
]

describe('onboarding first request', () => {
  test('client SDKs ping the project without a key', () => {
    for (const sdk of CLIENT_SDKS) {
      const { code } = buildOnboardingFirstRequest(sdk, {
        ...PROJECT,
        apiKey: 'standard_secret',
      })
      expect(code).toContain('https://fra.cloud.appwrite.io/v1')
      expect(code).not.toContain('v1/')
      expect(code).toContain('project1')
      expect(code).toContain('ping()')
      expect(code).not.toContain('standard_secret')
    }
  })

  test('server SDKs create a database with the key', () => {
    for (const sdk of SERVER_SDKS) {
      const { code } = buildOnboardingFirstRequest(sdk, {
        ...PROJECT,
        apiKey: 'standard_secret',
      })
      expect(code).toContain('https://fra.cloud.appwrite.io/v1')
      expect(code).toContain('project1')
      expect(code).toContain('standard_secret')
      expect(code).toContain('My database')
    }
  })

  test('uses a placeholder until a key exists', () => {
    const { code } = buildOnboardingFirstRequest('python', PROJECT)
    expect(code).toContain(
      `client.set_key('${ONBOARDING_API_KEY_PLACEHOLDER}')`,
    )
  })

  test('the Node.js request is one runnable script', () => {
    expect(
      buildOnboardingFirstRequest('node', { ...PROJECT, apiKey: 'key1' }),
    ).toEqual({
      file: 'index.mjs',
      language: 'javascript',
      code: [
        "import { Client, ID, TablesDB } from 'node-appwrite'",
        '',
        'const client = new Client()',
        "  .setEndpoint('https://fra.cloud.appwrite.io/v1')",
        "  .setProject('project1')",
        "  .setKey('key1')",
        '',
        'const tablesDB = new TablesDB(client)',
        '',
        'const database = await tablesDB.create({',
        '  databaseId: ID.unique(),',
        "  name: 'My database',",
        '})',
        '',
        'console.log(database.$id)',
      ].join('\n'),
    })
  })

  test('Deno imports the SDK its package manager names', () => {
    expect(
      buildOnboardingFirstRequest('deno', {
        ...PROJECT,
        packageManagerId: 'jsr',
      }).code,
    ).toContain("from 'jsr:@appwrite/sdk'")
    expect(
      buildOnboardingFirstRequest('deno', {
        ...PROJECT,
        packageManagerId: 'npm',
      }).code,
    ).toContain("from 'npm:node-appwrite'")
  })

  test('unknown SDKs fall back to the Web SDK', () => {
    expect(buildOnboardingFirstRequest('cobol', PROJECT)).toEqual(
      buildOnboardingFirstRequest('web', PROJECT),
    )
  })

  test('install overrides match the snippets that need them', () => {
    expect(getOnboardingInstallOverride('go')).toBe(
      'go get github.com/appwrite/sdk-for-go/v7',
    )
    expect(buildOnboardingFirstRequest('go', PROJECT).code).toContain(
      'github.com/appwrite/sdk-for-go/v7/appwrite',
    )
    expect(getOnboardingInstallOverride('dart')).toBe(
      'dart pub add dart_appwrite',
    )
    expect(buildOnboardingFirstRequest('dart', PROJECT).code).toContain(
      'package:dart_appwrite/dart_appwrite.dart',
    )
    expect(getOnboardingInstallOverride('node')).toBeNull()
  })
})

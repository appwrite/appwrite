import { expect, test } from 'bun:test'
import {
  buildConnectSdkPrompt,
  getInstallInstructions,
} from '@/components/pages/projects/$projectId/shared/connect-install'

test("the SDK tab's prompt keeps its own opening, files and notes", () => {
  const install = getInstallInstructions('node', 'npm')
  const prompt = buildConnectSdkPrompt({
    projectId: 'project-1',
    endpoint: 'https://fra.cloud.appwrite.io/v1',
    sdkLabel: 'Node.js',
    runtime: 'server',
    packageManagerLabel: 'npm',
    installTitle: install.title,
    installOptions: install.options,
    codeFiles: [{ label: 'index.js', code: 'ping()', language: 'javascript' }],
  })
  expect(prompt).toBe(
    [
      'Connect this app to Appwrite using the SDK setup below.',
      'Apply the install step and create each file with the exact contents shown.',
      '',
      '## Project',
      '',
      '- Project ID: `project-1`',
      '- Endpoint: `https://fra.cloud.appwrite.io/v1`',
      '- SDK / Platform: Node.js (server)',
      '- Package manager: npm',
      '',
      '## Install the Node.js SDK',
      '',
      '```bash',
      'npm install node-appwrite',
      '```',
      '',
      '## Project files',
      '',
      '### `index.js`',
      '',
      '```javascript',
      'ping()',
      '```',
      '',
      '## Notes',
      '',
      '- Server and backend code need an Appwrite API key with the right scopes. Create one in the project console and keep it secret (do not commit it).',
      '- Prefer the latest Appwrite SDK release when installing packages.',
      '- Docs: https://appwrite.io/docs',
      '',
    ].join('\n'),
  )
})

test('the prompt names the environment when the project is in one', () => {
  const input = {
    projectId: 'project-1',
    endpoint: 'https://fra.cloud.appwrite.io/v1',
    sdkLabel: 'Node.js',
    runtime: 'server' as const,
    installOptions: [],
    codeFiles: [],
  }
  expect(
    buildConnectSdkPrompt({ ...input, environmentId: 'staging' }),
  ).toContain('- Project ID: `project-1`\n- Environment ID: `staging`\n')
  expect(buildConnectSdkPrompt(input)).not.toContain('Environment ID')
})

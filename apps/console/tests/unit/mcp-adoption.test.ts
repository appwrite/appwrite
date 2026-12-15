import { describe, expect, test } from 'bun:test'
import { AGENT_SETUP_URL, API_KEY_CREATE_LINK } from '@/lib/seo/agent-setup'
import { generateAgentSetupMarkdown } from '@/lib/seo/agent-setup'
import { buildConnectMcpPrompt } from '@/lib/mcp-adoption'

describe('buildConnectMcpPrompt', () => {
  test('points the agent at the public setup page and includes the project', () => {
    const prompt = buildConnectMcpPrompt({
      projectId: 'proj_123',
      projectName: 'Acme',
      endpoint: 'https://fra.cloud.appwrite.io/v1',
      origin: 'https://appwrite.io',
    })

    expect(prompt).toContain(
      `Install Appwrite MCP, the latest CLI, and the matching official SDK by following ${AGENT_SETUP_URL}`,
    )
    expect(prompt).toContain('`proj_123`')
    expect(prompt).toContain('Acme')
    expect(prompt).toContain('- Endpoint: `https://fra.cloud.appwrite.io/v1`')
    expect(prompt).toContain('download it with curl')
    expect(prompt).not.toContain('npm install appwrite@latest')
  })

  test('leaves out the endpoint line when there is no endpoint', () => {
    const prompt = buildConnectMcpPrompt({
      projectId: 'proj_123',
      projectName: 'Acme',
      origin: 'https://appwrite.io',
    })

    expect(prompt).not.toContain('Endpoint')
    expect(prompt).not.toContain('``')
  })
})

describe('generateAgentSetupMarkdown', () => {
  test('is fetchable agent instructions for Appwrite MCP', () => {
    const markdown = generateAgentSetupMarkdown()
    expect(markdown).toContain('# Set up Appwrite and build with it')
    expect(markdown).toContain('https://mcp.appwrite.io')
    expect(markdown).toContain(AGENT_SETUP_URL)
    expect(markdown).not.toContain('—')
  })

  test('shows people reading along what happens and what changes', () => {
    const markdown = generateAgentSetupMarkdown()
    expect(markdown).toContain('## At a glance')
    expect(markdown).toContain('| Step | The agent | You |')
    expect(markdown).toContain('### What changes on your machine')
    expect(markdown).toContain('### What the agent never does')
  })

  test('prefers the plugins for Claude Code and Codex', () => {
    const markdown = generateAgentSetupMarkdown()
    expect(markdown).toContain(
      'claude plugin marketplace add anthropics/claude-plugins-official',
    )
    expect(markdown).toContain(
      'claude plugin install appwrite@claude-plugins-official',
    )
    expect(markdown).toContain(
      'codex plugin add app-6aa2c33323108191b17b9ccf4233b3ce@openai-curated-remote',
    )
    expect(markdown).toContain('claude mcp add appwrite')
    expect(markdown).toContain('codex mcp add appwrite')
  })

  test('sets up MCP, the CLI and the SDK without a separate skills install', () => {
    const markdown = generateAgentSetupMarkdown()
    expect(markdown).toContain('## 3. Connect Appwrite MCP')
    expect(markdown).not.toContain('skills add')
    expect(markdown).not.toContain('install the skills')
  })

  test('keeps sign-ins from blocking the agent', () => {
    const markdown = generateAgentSetupMarkdown()
    expect(markdown).toContain('**Never wait on a sign-in.**')
    expect(markdown).toContain(
      'appwrite login > "${TMPDIR:-/tmp}/appwrite-login.log" 2>&1 &',
    )
  })

  test('proposes a build and checks in once before building', () => {
    const markdown = generateAgentSetupMarkdown()
    expect(markdown).toContain('## 5. Propose the build and check in')
    expect(markdown).toContain('| The app needs | Appwrite | Set it up with |')
    expect(markdown).toContain(
      'Approve the sign-in, then reply "go", or change anything above.',
    )
  })

  test('asks only for the CLI sign-in before the build, and moves MCP to the hand-off', () => {
    const markdown = generateAgentSetupMarkdown()
    expect(markdown).toContain(
      'MCP sign-ins, reloads, and restarts go on the hand-off list, because the build does not use MCP.',
    )
    expect(markdown).toContain(
      '| Appwrite MCP | Installed, you sign in at the end |',
    )
    expect(markdown).not.toContain('<the MCP sign-in step for this agent')
    expect(markdown).toContain('Nothing in between waits on you.')
  })

  test('defaults to TanStack Start and deploys web apps to Appwrite Sites', () => {
    const markdown = generateAgentSetupMarkdown()
    expect(markdown).toContain(
      'recommend TanStack Start with TypeScript for web',
    )
    expect(markdown).toContain(
      '- **Ship**: deploy web apps to Appwrite Sites (step 9)',
    )
    expect(markdown).toContain('Deploy unless the user chose local only.')
  })

  test('never asks the user for a server key up front', () => {
    const markdown = generateAgentSetupMarkdown()
    expect(markdown).toContain(
      'Client-only apps (mobile, single-page apps) use client-side sessions and need no key.',
    )
    expect(markdown).toContain(
      '**On Appwrite Sites**, every server-rendered request carries a short-lived key in the `x-appwrite-key` header',
    )
    expect(markdown).toContain(
      'appwrite project create-ephemeral-key --scopes <scope> --duration 3600 --json --show-secrets',
    )
    expect(markdown).toContain(
      'apiKey: request.headers.get("x-appwrite-key") ?? process.env.APPWRITE_API_KEY!',
    )
    expect(markdown).toContain('--scopes sessions.write')
    expect(markdown).toContain('Never set `APPWRITE_API_KEY` on the site')
  })

  test('deletes its own test data instead of handing cleanup to the user', () => {
    const markdown = generateAgentSetupMarkdown()
    expect(markdown).toContain(
      'Once the checks pass, delete the test user and rows you created',
    )
    expect(markdown).toContain('appwrite users delete --user-id')
    expect(markdown).toContain(
      '| Test data | A test user and rows, to verify the build | Deleted once the checks pass |',
    )
  })

  test('links or creates the project and registers its platforms', () => {
    const markdown = generateAgentSetupMarkdown()
    expect(markdown).toContain('## 6. Link or create the project')
    expect(markdown).toContain('appwrite init project')
    expect(markdown).toContain(
      'appwrite project create-web-platform --platform-id "web-local"',
    )
    expect(markdown).toContain('general_unknown_origin')
  })

  test('keeps API keys out of client code, chat, and git', () => {
    const markdown = generateAgentSetupMarkdown()
    expect(markdown).toContain('Do not invent an API key')
    expect(markdown).toContain('never put one in client code')
    expect(markdown).toContain('Never echo the key in chat or commit it.')
    expect(markdown).toContain('x-appwrite-key')
  })

  test('saves the prefilled key link for code that runs outside Sites', () => {
    const markdown = generateAgentSetupMarkdown()
    expect(API_KEY_CREATE_LINK).toBe(
      'https://appwrite.io/projects/<projectId>/api-keys?name=<App>%20server&scopes=<scope>,<scope>',
    )
    expect(markdown).toContain(API_KEY_CREATE_LINK)
    expect(markdown).toContain('Only then, and only on the hand-off list')
    expect(markdown).toContain('it carries no `keys.write`')
    expect(markdown).not.toContain('project_create_key')
  })

  test('checks row security with --raw, which keeps $permissions', () => {
    const markdown = generateAgentSetupMarkdown()
    expect(markdown).toContain('--table-id "<tableId>" --raw')
    expect(markdown).toContain('`--json` leaves out `$permissions`')
  })

  test('keeps user-scoped SSR requests on the session, not an API key', () => {
    const markdown = generateAgentSetupMarkdown()
    expect(markdown).toContain(
      'Server code that acts as the signed-in user uses a session client with the session secret from the cookie, and needs no key.',
    )
    expect(markdown).toContain(
      'SSR sign-in handlers that create sessions (`sessions.write`)',
    )
  })

  test('provisions the Appwrite user before bridging another auth provider', () => {
    const markdown = generateAgentSetupMarkdown()
    expect(markdown).toContain('finds or creates the matching Appwrite user')
    expect(markdown).toContain(
      '`users.createToken()`, which needs an existing user',
    )
  })

  test('instructs the agent to install the matching official SDKs at latest', () => {
    const markdown = generateAgentSetupMarkdown()
    expect(markdown).toContain('## 7. Install the matching official SDKs')
    expect(markdown).toContain('npm install appwrite@latest')
    expect(markdown).toContain('@appwrite.io/react')
    expect(markdown).toContain('npm install node-appwrite@latest')
    expect(markdown).toContain('npm install react-native-appwrite@latest')
    expect(markdown).toContain('deno add jsr:@appwrite/sdk')
    expect(markdown).toContain('flutter pub add appwrite')
    expect(markdown).toContain('dart pub add dart_appwrite')
    expect(markdown).toContain('pip install -U appwrite')
    expect(markdown).toContain('composer require appwrite/appwrite')
    expect(markdown).toContain('bundle add appwrite')
    expect(markdown).toContain('dotnet add package Appwrite')
    expect(markdown).toContain('go get github.com/appwrite/sdk-for-go@latest')
    expect(markdown).toContain('io.appwrite:sdk-for-android')
    expect(markdown).toContain('io.appwrite:sdk-for-kotlin')
    expect(markdown).toContain('sdk-for-apple')
    expect(markdown).toContain('sdk-for-swift')
    expect(markdown).toContain('cargo add appwrite')
  })

  test('builds the first slice from schema config', () => {
    const markdown = generateAgentSetupMarkdown()
    expect(markdown).toContain('## 8. Build the first working slice')
    expect(markdown).toContain('appwrite push tables --all --force')
    expect(markdown).toContain(
      "Without the user's approval of the specific change, use it only on a project you created in this session.",
    )
    expect(markdown).toContain(
      'run it again with `--force` only after they approve that change.',
    )
    expect(markdown).toContain(
      'run `appwrite pull tables` and `appwrite pull buckets` first',
    )
    expect(markdown).not.toContain('or one with no tables yet')
    expect(markdown).toContain('appwrite generate')
    expect(markdown).toContain('Never grant write access to `any`.')
  })

  test('hands off with capabilities picked for the app, for senior developers', () => {
    const markdown = generateAgentSetupMarkdown()
    expect(markdown).toContain('### Write for a senior developer')
    expect(markdown).toContain('## 10. Hand off')
    expect(markdown).toContain('**Next with Appwrite**')
    expect(markdown).toContain('## Appwrite reference for the hand-off')
  })

  test('starts a Zero project when there is no project, where Zero is released', () => {
    const markdown = generateAgentSetupMarkdown(true)
    const zero = markdown.indexOf('## No Appwrite project yet')

    expect(zero).toBeGreaterThan(-1)
    expect(zero).toBeLessThan(
      markdown.indexOf('## 1. Check what is already set up'),
    )
    expect(markdown).toContain('npx appwrite-cli@latest zero')
    expect(markdown).toContain('- **Steps 2 to 4**: skip them.')
    expect(markdown).toContain(
      'scaffold first, then run the command instead of linking or creating a project',
    )
    expect(markdown).toContain(
      'start one as described in "No Appwrite project yet"',
    )
    expect(markdown).toContain('the agent builds on an Appwrite Zero project')
    expect(markdown).toContain('Build the whole app on Appwrite, end to end')
    expect(markdown).toContain('monitors, a firewall, and AI code review')
    expect(markdown).toContain('managed PostgreSQL and MySQL')
    expect(markdown).not.toContain('—')
  })

  test('leaves Zero out where it is not released', () => {
    const markdown = generateAgentSetupMarkdown(false)

    expect(markdown).not.toContain('No Appwrite project yet')
    expect(markdown).not.toContain('appwrite-cli@latest zero')
    expect(markdown).toContain(
      '- **No project yet**: `appwrite init project` links an existing project or creates one',
    )
    expect(markdown).toContain('Build the whole app on Appwrite, end to end')
  })

  test('names Grok Build where Cursor used to be', () => {
    const markdown = generateAgentSetupMarkdown()
    expect(markdown).toContain('### Grok Build')
    expect(markdown).toContain('~/.cursor/mcp.json')
    expect(markdown).not.toContain('### Cursor')
    expect(markdown).not.toContain('grok mcp add')
  })

  test('skips the MCP setup when MCP is already connected', () => {
    const markdown = generateAgentSetupMarkdown()
    expect(markdown).toContain('MCP is connected. Skip step 3.')
  })
})

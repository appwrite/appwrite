import { describe, expect, test } from 'bun:test'
import {
  AI_CONNECT_API_KEY_PLACEHOLDER,
  AI_CONNECT_API_KEY_SCOPES,
  AI_CONNECT_ENTRIES,
  buildAIConnectPrompt,
  getAIConnectDefaultPackageManager,
  getAIConnectEntries,
  getAIConnectEntry,
  getAIOpenAICompatibleBaseUrl,
  type AIConnectContext,
  type AIConnectEntry,
} from '@/lib/ai/connect-snippets'

const endpoint = 'https://fra.cloud.appwrite.io/v1'
const projectId = 'project-1'

const ctx: AIConnectContext = {
  endpoint,
  projectId,
  baseUrl: getAIOpenAICompatibleBaseUrl(endpoint, projectId),
  // An OpenRouter model: its ID has slashes of its own.
  model: 'openrouter/anthropic/claude-sonnet-5.5',
}

function codeOf(entry: AIConnectEntry): string {
  return entry
    .files(ctx)
    .map((file) => file.code)
    .join('\n')
}

function fileOf(entryId: string, label: string) {
  const file = getAIConnectEntry(entryId)
    ?.files(ctx)
    .find((item) => item.label === label)
  if (!file) throw new Error(`No file "${label}" in "${entryId}"`)
  return file
}

/**
 * The names OpenAI gives its own API, which a snippet has to spell the way
 * OpenAI does. Nothing else in a snippet may use the word.
 */
const OPENAI_NAMES = [
  /chat\.completions/g,
  /\/chat\/completions/g,
  /Chat Completions/g,
]

function withoutOpenAINames(entry: AIConnectEntry): string {
  let code = codeOf(entry)
  for (const name of OPENAI_NAMES) code = code.replace(name, '')
  // The OpenAI SDK samples name their variable the way OpenAI's docs do.
  if (entry.id === 'openai') {
    code = code.replace(/\bcompletion\b(?= =|\.choices)/g, '')
  }
  return code
}

describe('AI connect catalog', () => {
  test('builds the OpenAI-compatible base URL of a project', () => {
    expect(ctx.baseUrl).toBe(
      'https://fra.cloud.appwrite.io/v1/ai/projects/project-1/openai',
    )
    expect(
      getAIOpenAICompatibleBaseUrl('http://localhost/v1/', 'project-1'),
    ).toBe('http://localhost/v1/ai/projects/project-1/openai')
  })

  test('lists the SDKs and the tools, in order', () => {
    expect(getAIConnectEntries('sdk').map((entry) => entry.id)).toEqual([
      'appwrite',
      'openai',
      'vercel-ai-sdk',
      'langchain',
      'llamaindex',
      'curl',
    ])
    expect(getAIConnectEntries('tool').map((entry) => entry.id)).toEqual([
      'opencode',
      'continue',
      'cline',
      'zed',
      'aider',
      'librechat',
      'open-webui',
      'n8n',
      'goose',
      'jan',
    ])
  })

  test('both categories have entries, and every entry is in one of them', () => {
    const sdks = getAIConnectEntries('sdk')
    const tools = getAIConnectEntries('tool')
    expect(sdks.length).toBeGreaterThan(0)
    expect(tools.length).toBeGreaterThan(0)
    expect(sdks.length + tools.length).toBe(AI_CONNECT_ENTRIES.length)
  })

  test('entry IDs are unique and can be looked up', () => {
    const ids = AI_CONNECT_ENTRIES.map((entry) => entry.id)
    expect(new Set(ids).size).toBe(ids.length)
    for (const entry of AI_CONNECT_ENTRIES) {
      expect(getAIConnectEntry(entry.id)).toBe(entry)
    }
    expect(getAIConnectEntry('unknown')).toBeUndefined()
    expect(getAIConnectEntry(null)).toBeUndefined()
  })

  test('leaves out Cursor, Codex CLI and Roo Code', () => {
    for (const entry of AI_CONNECT_ENTRIES) {
      expect(`${entry.id} ${entry.name}`).not.toMatch(/cursor|codex|roo/i)
    }
  })

  test('only the Appwrite SDK is not OpenAI-compatible', () => {
    expect(
      AI_CONNECT_ENTRIES.filter((entry) => !entry.openaiCompatible).map(
        (entry) => entry.id,
      ),
    ).toEqual(['appwrite'])
  })

  test('docs links are HTTPS links to public pages', () => {
    for (const entry of AI_CONNECT_ENTRIES) {
      if (entry.docsUrl === undefined) continue
      expect(entry.docsUrl).toMatch(/^https:\/\/[a-z0-9.-]+\//)
    }
  })

  test('the key the dialog offers can create and read generations', () => {
    expect(AI_CONNECT_API_KEY_SCOPES).toEqual([
      'ai.generations.read',
      'ai.generations.write',
    ])
  })
})

describe('AI connect snippets', () => {
  test.each(AI_CONNECT_ENTRIES.map((entry) => [entry.id, entry] as const))(
    '%s has files with a label, a language and code',
    (_id, entry) => {
      const files = entry.files(ctx)
      expect(files.length).toBeGreaterThan(0)
      const labels = files.map((file) => file.label)
      expect(new Set(labels).size).toBe(labels.length)
      for (const file of files) {
        expect(file.label).not.toBe('')
        expect(file.language).not.toBe('')
        expect(file.code.trim()).toBe(file.code)
        expect(file.code).not.toBe('')
      }
    },
  )

  test.each(AI_CONNECT_ENTRIES.map((entry) => [entry.id, entry] as const))(
    '%s names the model, and the base URL or the endpoint and project ID',
    (_id, entry) => {
      const code = codeOf(entry)
      expect(code).toContain(ctx.model)
      // The project ID is part of the base URL.
      expect(code).toContain(projectId)
      if (entry.openaiCompatible) {
        expect(code).toContain(ctx.baseUrl)
      } else {
        expect(code).toContain(`'${endpoint}'`)
        expect(code).toContain(`'${projectId}'`)
        expect(code).not.toContain(ctx.baseUrl)
      }
    },
  )

  test.each(AI_CONNECT_ENTRIES.map((entry) => [entry.id, entry] as const))(
    '%s leaves only the API key to fill in',
    (_id, entry) => {
      const code = codeOf(entry)
      expect(code).toContain(AI_CONNECT_API_KEY_PLACEHOLDER)
      expect(
        code.replaceAll(AI_CONNECT_API_KEY_PLACEHOLDER, '').match(/<[A-Z_]+>/g),
      ).toBeNull()
      expect(code).not.toContain('undefined')
      expect(code).not.toContain('[object Object]')
    },
  )

  test.each(AI_CONNECT_ENTRIES.map((entry) => [entry.id, entry] as const))(
    '%s uses the word OpenAI has for its API only in the names OpenAI defines',
    (_id, entry) => {
      expect(withoutOpenAINames(entry)).not.toMatch(/completion/i)
    },
  )

  test('snippets follow a changed model, project and endpoint', () => {
    const other: AIConnectContext = {
      endpoint: 'https://nyc.cloud.appwrite.io/v1',
      projectId: 'project-2',
      baseUrl: getAIOpenAICompatibleBaseUrl(
        'https://nyc.cloud.appwrite.io/v1',
        'project-2',
      ),
      model: 'appwrite/gpt-5.2',
    }
    for (const entry of AI_CONNECT_ENTRIES) {
      const code = entry
        .files(other)
        .map((file) => file.code)
        .join('\n')
      expect(code).toContain('appwrite/gpt-5.2')
      expect(code).toContain('project-2')
      expect(code).toContain('https://nyc.cloud.appwrite.io/v1')
      expect(code).not.toContain(ctx.model)
      expect(code).not.toContain(projectId)
      expect(code).not.toContain(endpoint)
    }
  })

  test('JSON snippets parse', () => {
    const jsonFiles = AI_CONNECT_ENTRIES.flatMap((entry) =>
      entry
        .files(ctx)
        .filter((file) => file.language === 'json')
        .map((file) => ({ entry: entry.id, ...file })),
    )
    expect(jsonFiles.map((file) => `${file.entry}/${file.label}`)).toEqual([
      'opencode/opencode.json',
      'zed/settings.json',
      'goose/appwrite.json',
    ])
    for (const file of jsonFiles) {
      expect(() => JSON.parse(file.code)).not.toThrow()
    }
  })

  test('the OpenCode config names the provider, the base URL and the model', () => {
    const config = JSON.parse(fileOf('opencode', 'opencode.json').code)
    expect(config.provider.appwrite.npm).toBe('@ai-sdk/openai-compatible')
    expect(config.provider.appwrite.options).toEqual({
      baseURL: ctx.baseUrl,
      apiKey: AI_CONNECT_API_KEY_PLACEHOLDER,
    })
    expect(config.provider.appwrite.models).toEqual({
      [ctx.model]: { name: ctx.model },
    })
  })

  test('the Zed settings keep the key out of settings.json', () => {
    const settings = fileOf('zed', 'settings.json')
    expect(settings.path).toBe('~/.config/zed/settings.json')
    expect(settings.code).not.toContain(AI_CONNECT_API_KEY_PLACEHOLDER)
    const provider = JSON.parse(settings.code).language_models.openai_compatible
      .appwrite
    expect(provider.api_url).toBe(ctx.baseUrl)
    expect(provider.available_models).toEqual([
      { name: ctx.model, display_name: ctx.model, max_tokens: 128000 },
    ])
    expect(fileOf('zed', 'Terminal').code).toContain(
      `export APPWRITE_API_KEY=${AI_CONNECT_API_KEY_PLACEHOLDER}`,
    )
  })

  test('the Goose provider points at the chat endpoint and reads the key from the environment', () => {
    const provider = JSON.parse(fileOf('goose', 'appwrite.json').code)
    expect(provider.base_url).toBe(`${ctx.baseUrl}/chat/completions`)
    expect(provider.api_key_env).toBe('APPWRITE_API_KEY')
    expect(provider.models).toEqual([
      { name: ctx.model, context_limit: 128000 },
    ])
    expect(fileOf('goose', 'appwrite.json').code).not.toContain(
      AI_CONNECT_API_KEY_PLACEHOLDER,
    )
    expect(fileOf('goose', 'Terminal').code).toContain(
      `export APPWRITE_API_KEY="${AI_CONNECT_API_KEY_PLACEHOLDER}"`,
    )
  })

  test('LibreChat reads the key from its .env file', () => {
    const config = fileOf('librechat', 'librechat.yaml').code
    expect(config).toContain("apiKey: '${APPWRITE_API_KEY}'")
    expect(config).toContain(`baseURL: '${ctx.baseUrl}'`)
    expect(config).not.toContain(AI_CONNECT_API_KEY_PLACEHOLDER)
    expect(fileOf('librechat', '.env').code).toBe(
      `APPWRITE_API_KEY=${AI_CONNECT_API_KEY_PLACEHOLDER}`,
    )
  })

  test('the Appwrite SDK samples call the AI service, and one streams', () => {
    expect(
      getAIConnectEntry('appwrite')
        ?.files(ctx)
        .map((file) => file.label),
    ).toEqual(['Streaming', 'Non-streaming'])
    for (const [label, method] of [
      ['Non-streaming', 'await ai.createTextGeneration({'],
      ['Streaming', 'ai.createTextGenerationStream({'],
    ]) {
      const { code } = fileOf('appwrite', label)
      expect(code).toContain("import { Client, Ai } from 'node-appwrite';")
      expect(code).toContain(`.setKey('${AI_CONNECT_API_KEY_PLACEHOLDER}')`)
      expect(code).toContain(method)
    }
    expect(fileOf('appwrite', 'Streaming').code).toContain(
      'for await (const event of stream)',
    )
  })

  test('OpenAI-compatible SDK samples send the key and the base URL', () => {
    expect(fileOf('openai', 'Node.js').code).toContain(
      `baseURL: '${ctx.baseUrl}'`,
    )
    expect(fileOf('openai', 'Python').code).toContain(
      `base_url="${ctx.baseUrl}"`,
    )
    expect(fileOf('curl', 'Terminal').code).toContain(
      `curl ${ctx.baseUrl}/chat/completions \\\n  -H "Content-Type: application/json" \\\n  -H "Authorization: Bearer ${AI_CONNECT_API_KEY_PLACEHOLDER}"`,
    )
    expect(fileOf('aider', 'Terminal').code).toContain(
      `aider --model openai/${ctx.model}`,
    )
  })

  test('tools set up in their own settings get numbered steps as plain text', () => {
    for (const id of ['cline', 'open-webui', 'n8n', 'jan']) {
      const files = getAIConnectEntry(id)?.files(ctx) ?? []
      expect(files.map((file) => file.label)).toEqual(['Settings'])
      expect(files[0].language).toBe('plaintext')
      expect(files[0].code.startsWith('1. ')).toBe(true)
      expect(files[0].code).toContain('\n2. ')
    }
  })

  test('snippets have no em dashes', () => {
    for (const entry of AI_CONNECT_ENTRIES) {
      expect(codeOf(entry)).not.toContain('—')
    }
  })
})

describe('the AI connect prompt', () => {
  const input = {
    projectId,
    projectName: 'My project',
    endpoint,
    model: ctx.model,
  }

  test("a model's drawer copies the same text as the Connect dialog's AI tab", () => {
    // The drawer names only the language; the AI tab also sends the package
    // manager it starts on.
    const drawer = buildAIConnectPrompt({
      ...input,
      entryId: 'appwrite',
      languageId: 'node',
    })
    const connect = buildAIConnectPrompt({
      ...input,
      entryId: 'appwrite',
      languageId: 'node',
      packageManagerId: getAIConnectDefaultPackageManager('node'),
    })
    expect(drawer).toBe(connect)
  })

  test('the Appwrite SDK prompt has the install step, both samples and the key', () => {
    const prompt = buildAIConnectPrompt({
      ...input,
      entryId: 'appwrite',
      languageId: 'python',
    })
    expect(prompt).toStartWith(
      'Call AI models from this app through Appwrite, using the setup below.\n',
    )
    expect(prompt).toContain('- Project ID: `project-1`')
    expect(prompt).toContain('- Project name: My project')
    expect(prompt).toContain(`- Endpoint: \`${endpoint}\``)
    expect(prompt).toContain('- SDK / Platform: Appwrite SDK, Python\n')
    expect(prompt).toContain(`- Model: \`${ctx.model}\``)
    expect(prompt).toContain('## Install the Python SDK')
    expect(prompt).toContain('pip install appwrite')
    expect(prompt).toContain('## Code')
    expect(prompt.indexOf('### `Streaming`')).toBeLessThan(
      prompt.indexOf('### `Non-streaming`'),
    )
    expect(prompt).toContain('ai.create_text_generation_stream(')
    expect(prompt).toContain('ai.create_text_generation(')
    expect(prompt).toContain(
      `- Replace \`${AI_CONNECT_API_KEY_PLACEHOLDER}\` with an Appwrite API key that has the \`ai.generations.write\` scope.`,
    )
    expect(prompt).toContain('`<providerId>/<model>`')
    expect(prompt).toContain('- Prefer the latest Appwrite SDK release')
    expect(prompt).not.toContain('Base URL')
  })

  test('a tool prompt has its steps and the base URL, and no install step', () => {
    const tool = getAIConnectEntries('tool')[0]
    const prompt = buildAIConnectPrompt({ ...input, entryId: tool.id })
    expect(prompt).toStartWith(
      `Set up ${tool.name} to call AI models through Appwrite, using the steps below.\n`,
    )
    expect(prompt).toContain(`- SDK / Platform: ${tool.name}\n`)
    expect(prompt).toContain(`- Base URL: \`${ctx.baseUrl}\``)
    expect(prompt).toContain('## Setup')
    expect(prompt).toContain('`Authorization: Bearer`')
    expect(prompt).not.toContain('## Install')
    expect(prompt).not.toContain('Prefer the latest Appwrite SDK release')
  })
})

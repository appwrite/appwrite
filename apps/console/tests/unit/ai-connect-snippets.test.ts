import { describe, expect, test } from 'bun:test'
import {
  AI_CONNECT_API_KEY_PLACEHOLDER,
  AI_CONNECT_API_KEY_SCOPES,
  AI_CONNECT_ENTRIES,
  AI_CONNECT_FALLBACK_CONTEXT_TOKENS,
  buildAIConnectPrompt,
  getAIConnectDefaultPackageManager,
  getAIConnectEntries,
  getAIConnectEntry,
  getAIConnectModels,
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

  test('coding agents are the entries that send tools', () => {
    expect(
      AI_CONNECT_ENTRIES.filter((entry) => entry.sendsTools).map(
        (entry) => entry.id,
      ),
    ).toEqual(['opencode', 'continue', 'cline', 'zed', 'goose'])
  })

  test('an entry that sends tools is offered the models that take them', () => {
    const models = [
      { id: 'appwrite/a', supportedParameters: ['messages', 'temperature'] },
      { id: 'appwrite/b', supportedParameters: ['messages', 'tools'] },
      { id: 'appwrite/c', supportedParameters: ['tools', 'toolChoice'] },
    ]
    const tool = getAIConnectEntry('opencode')!
    const sdk = getAIConnectEntry('openai')!
    expect(getAIConnectModels(models, tool).map((model) => model.id)).toEqual([
      'appwrite/b',
      'appwrite/c',
    ])
    expect(getAIConnectModels(models, sdk)).toEqual(models)
    // When no model says it takes tools, every model is offered.
    const withoutTools = models.slice(0, 1)
    expect(getAIConnectModels(withoutTools, tool)).toEqual(withoutTools)
    expect(getAIConnectModels([], tool)).toEqual([])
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

  test('the OpenCode config names the provider, the base URL and the model, and reads the key from the environment', () => {
    const file = fileOf('opencode', 'opencode.json')
    const config = JSON.parse(file.code)
    // `providers`, `package` and `settings`: `provider`, `npm` and `options` are deprecated.
    expect(config.provider).toBeUndefined()
    const provider = config.providers.appwrite
    expect(provider.package).toBe('@opencode/ai/providers/openai-compatible')
    expect(provider.settings).toEqual({ baseURL: ctx.baseUrl })
    // `env` names the variable; the key itself is never in the file.
    expect(provider.env).toEqual(['APPWRITE_API_KEY'])
    expect(file.code).not.toContain(AI_CONNECT_API_KEY_PLACEHOLDER)
    expect(provider.models).toEqual({ [ctx.model]: { name: ctx.model } })
    // The default model is the provider ID, a slash, and the model's key.
    expect(config.model).toBe(`appwrite/${ctx.model}`)
    expect(fileOf('opencode', 'Terminal').code).toContain(
      `export APPWRITE_API_KEY=${AI_CONNECT_API_KEY_PLACEHOLDER}\nopencode`,
    )
  })

  test('Continue can use the model in Agent mode', () => {
    const config = fileOf('continue', 'config.yaml').code
    expect(config).toContain('    useResponsesApi: false\n')
    expect(config).toContain('    capabilities:\n      - tool_use')
  })

  test('the Zed settings keep the key out of settings.json', () => {
    const settings = fileOf('zed', 'settings.json')
    expect(settings.path).toBe('~/.config/zed/settings.json')
    expect(settings.code).not.toContain(AI_CONNECT_API_KEY_PLACEHOLDER)
    const provider = JSON.parse(settings.code).language_models.openai_compatible
      .appwrite
    expect(provider.api_url).toBe(ctx.baseUrl)
    expect(provider.available_models).toEqual([
      {
        name: ctx.model,
        display_name: ctx.model,
        max_tokens: AI_CONNECT_FALLBACK_CONTEXT_TOKENS,
      },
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
      { name: ctx.model, context_limit: AI_CONNECT_FALLBACK_CONTEXT_TOKENS },
    ])
    expect(fileOf('goose', 'appwrite.json').code).not.toContain(
      AI_CONNECT_API_KEY_PLACEHOLDER,
    )
    expect(fileOf('goose', 'Terminal').code).toContain(
      `export APPWRITE_API_KEY="${AI_CONNECT_API_KEY_PLACEHOLDER}"\ngoose session --provider appwrite --model ${ctx.model}`,
    )
  })

  test("Zed and Goose are told the model's context window when it says", () => {
    const withContext = { ...ctx, contextTokens: 262144 }
    const zed = JSON.parse(
      getAIConnectEntry('zed')
        ?.files(withContext)
        .find((file) => file.label === 'settings.json')?.code ?? '',
    )
    expect(
      zed.language_models.openai_compatible.appwrite.available_models[0]
        .max_tokens,
    ).toBe(262144)
    const goose = JSON.parse(
      getAIConnectEntry('goose')
        ?.files(withContext)
        .find((file) => file.label === 'appwrite.json')?.code ?? '',
    )
    expect(goose.models[0].context_limit).toBe(262144)
  })

  test('LibreChat reads the key from its .env file', () => {
    const config = fileOf('librechat', 'librechat.yaml').code
    // LibreChat ignores a config without its version.
    expect(config).toStartWith('version: 1.3.19\nendpoints:\n')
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

  test('the SDK samples print an answer', () => {
    expect(fileOf('vercel-ai-sdk', 'index.ts').code).toEndWith(
      'console.log(text);',
    )
    expect(fileOf('langchain', 'JavaScript').code).toEndWith(
      "const response = await model.invoke('Hello!');\nconsole.log(response.content);",
    )
    expect(fileOf('langchain', 'Python').code).toEndWith(
      'response = model.invoke("Hello!")\nprint(response.content)',
    )
    expect(fileOf('llamaindex', 'Python').code).toEndWith(
      'print(llm.complete("Hello!"))',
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

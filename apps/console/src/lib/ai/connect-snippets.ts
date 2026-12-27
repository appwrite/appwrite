/**
 * What the "AI" tab of the project Connect dialog offers: the SDKs that call
 * the AI service from code, and the tools that are set up with the project's
 * OpenAI-compatible base URL and an API key. Each entry is checked against the
 * tool's own docs. Pure data: no React, so the snippets can be tested.
 */

import type { CodeBlockLanguage } from '@/components/global/shared/CodeBlock'
import {
  getAITextGenerationSamples,
  type AISDKSample,
} from '@/lib/ai/sdk-snippets'
import { AI_CONNECT_API_KEY_PLACEHOLDER } from '@/lib/ai/snippet-placeholders'
import { PACKAGE_MANAGER_OPTIONS } from '@/components/pages/projects/$projectId/shared/connect-sdks'
import {
  buildConnectSdkPrompt,
  getInstallInstructions,
} from '@/components/pages/projects/$projectId/shared/connect-install'

export {
  AI_CONNECT_API_KEY_PLACEHOLDER,
  AI_CONNECT_MODEL_PLACEHOLDER,
} from '@/lib/ai/snippet-placeholders'

/** Scopes of the key the "Create AI API key" button offers. */
export const AI_CONNECT_API_KEY_SCOPES = [
  'ai.generations.read',
  'ai.generations.write',
] as const

export type AIConnectCategory = 'sdk' | 'tool'

export type AIConnectContext = {
  /** API endpoint of the project's region, such as `https://fra.cloud.appwrite.io/v1`. */
  endpoint: string
  projectId: string
  /** Base URL of the project's OpenAI-compatible API. */
  baseUrl: string
  /** Model to call, as `<providerId>/<model>`. */
  model: string
  /** The model's context window, in tokens, when the model says. */
  contextTokens?: number | null
}

/** Context window a tool is told of when the model doesn't say. */
export const AI_CONNECT_FALLBACK_CONTEXT_TOKENS = 128000

export type AIConnectFile = {
  label: string
  language: CodeBlockLanguage
  code: string
  /** The file the snippet belongs in, when the tool reads it from one place. */
  path?: string
}

export type AIConnectEntry = {
  id: string
  /** Name of the SDK or tool. A proper noun: not translated. */
  name: string
  category: AIConnectCategory
  /** Whether it is set up with the OpenAI-compatible base URL. */
  openaiCompatible: boolean
  /**
   * Whether it sends tools with every request, as coding agents do. Only a
   * model that takes the `tools` param works with it.
   */
  sendsTools?: boolean
  docsUrl?: string
  files: (ctx: AIConnectContext) => AIConnectFile[]
  /**
   * The samples of each server SDK, for an entry that is picked per
   * language. Its `files` are those of the first language.
   */
  sdks?: (ctx: AIConnectContext) => AISDKSample[]
}

/** The files of one server SDK: streaming first, as most apps show the answer while it is written. */
export function getAISDKFiles(sample: AISDKSample): AIConnectFile[] {
  return [
    {
      label: 'Streaming',
      language: sample.streaming.language,
      code: sample.streaming.code,
    },
    {
      label: 'Non-streaming',
      language: sample.nonStreaming.language,
      code: sample.nonStreaming.code,
    },
  ]
}

/** Base URL an OpenAI-compatible SDK or tool is given for a project. */
export function getAIOpenAICompatibleBaseUrl(
  endpoint: string,
  projectId: string,
): string {
  return `${endpoint.replace(/\/+$/, '')}/ai/projects/${projectId}/openai`
}

/** A model the dialog can suggest: its ID and the params it takes. */
export type AIConnectModel = {
  /** As `<providerId>/<model>`. */
  id: string
  supportedParameters: string[]
  contextTokens?: number | null
}

/**
 * The models to suggest for an entry, in the order given. An entry that sends
 * tools gets the models that take them, when there are any: the others refuse
 * its requests.
 */
export function getAIConnectModels(
  models: AIConnectModel[],
  entry: Pick<AIConnectEntry, 'sendsTools'>,
): AIConnectModel[] {
  if (!entry.sendsTools) return models
  const withTools = models.filter((model) =>
    model.supportedParameters.includes('tools'),
  )
  return withTools.length > 0 ? withTools : models
}

const KEY = AI_CONNECT_API_KEY_PLACEHOLDER

const SDK_ENTRIES: AIConnectEntry[] = [
  {
    id: 'appwrite',
    name: 'Appwrite SDK',
    category: 'sdk',
    openaiCompatible: false,
    sdks: getAITextGenerationSamples,
    files: (ctx) => getAISDKFiles(getAITextGenerationSamples(ctx)[0]),
  },
  {
    id: 'openai',
    name: 'OpenAI SDK',
    category: 'sdk',
    openaiCompatible: true,
    docsUrl: 'https://developers.openai.com/api/docs/libraries',
    files: ({ baseUrl, model }) => [
      {
        label: 'Node.js',
        language: 'typescript',
        code: `import OpenAI from 'openai';

const client = new OpenAI({
  apiKey: '${KEY}',
  baseURL: '${baseUrl}',
});

const completion = await client.chat.completions.create({
  model: '${model}',
  messages: [{ role: 'user', content: 'Hello!' }],
});

console.log(completion.choices[0].message.content);`,
      },
      {
        label: 'Python',
        language: 'python',
        code: `from openai import OpenAI

client = OpenAI(
    api_key="${KEY}",
    base_url="${baseUrl}",
)

completion = client.chat.completions.create(
    model="${model}",
    messages=[{"role": "user", "content": "Hello!"}],
)
print(completion.choices[0].message.content)`,
      },
    ],
  },
  {
    id: 'vercel-ai-sdk',
    name: 'Vercel AI SDK',
    category: 'sdk',
    openaiCompatible: true,
    docsUrl: 'https://ai-sdk.dev/providers/openai-compatible-providers',
    files: ({ baseUrl, model }) => [
      {
        label: 'index.ts',
        language: 'typescript',
        code: `import { createOpenAICompatible } from '@ai-sdk/openai-compatible';
import { generateText } from 'ai';

const appwrite = createOpenAICompatible({
  name: 'appwrite',
  apiKey: '${KEY}',
  baseURL: '${baseUrl}',
});

const { text } = await generateText({
  model: appwrite('${model}'),
  prompt: 'Hello!',
});

console.log(text);`,
      },
    ],
  },
  {
    id: 'langchain',
    name: 'LangChain',
    category: 'sdk',
    openaiCompatible: true,
    docsUrl:
      'https://docs.langchain.com/oss/javascript/integrations/chat/openai',
    files: ({ baseUrl, model }) => [
      {
        label: 'JavaScript',
        language: 'typescript',
        code: `import { ChatOpenAI } from '@langchain/openai';

const model = new ChatOpenAI({
  model: '${model}',
  apiKey: '${KEY}',
  configuration: {
    baseURL: '${baseUrl}',
  },
  useResponsesApi: false,
});

const response = await model.invoke('Hello!');
console.log(response.content);`,
      },
      {
        label: 'Python',
        language: 'python',
        code: `from langchain_openai import ChatOpenAI

model = ChatOpenAI(
    model="${model}",
    api_key="${KEY}",
    base_url="${baseUrl}",
    use_responses_api=False,
)

response = model.invoke("Hello!")
print(response.content)`,
      },
    ],
  },
  {
    id: 'llamaindex',
    name: 'LlamaIndex',
    category: 'sdk',
    openaiCompatible: true,
    docsUrl:
      'https://developers.llamaindex.ai/python/framework-api-reference/llms/openai_like/',
    files: ({ baseUrl, model }) => [
      {
        label: 'Python',
        language: 'python',
        code: `# pip install llama-index-llms-openai-like
from llama_index.llms.openai_like import OpenAILike

llm = OpenAILike(
    model="${model}",
    api_base="${baseUrl}",
    api_key="${KEY}",
    is_chat_model=True,
    is_function_calling_model=True,
)

print(llm.complete("Hello!"))`,
      },
    ],
  },
  {
    id: 'curl',
    name: 'cURL',
    category: 'sdk',
    openaiCompatible: true,
    files: ({ baseUrl, model }) => [
      {
        label: 'Terminal',
        language: 'bash',
        code: `curl ${baseUrl}/chat/completions \\
  -H "Content-Type: application/json" \\
  -H "Authorization: Bearer ${KEY}" \\
  -d '{
    "model": "${model}",
    "messages": [{ "role": "user", "content": "Hello!" }]
  }'`,
      },
    ],
  },
]

const TOOL_ENTRIES: AIConnectEntry[] = [
  {
    id: 'opencode',
    name: 'OpenCode',
    category: 'tool',
    openaiCompatible: true,
    sendsTools: true,
    docsUrl: 'https://opencode.ai/docs/providers/',
    files: ({ baseUrl, model }) => [
      {
        label: 'opencode.json',
        language: 'json',
        path: 'opencode.json',
        code: `{
  "$schema": "https://opencode.ai/config.json",
  "providers": {
    "appwrite": {
      "name": "Appwrite",
      "env": ["APPWRITE_API_KEY"],
      "package": "@opencode/ai/providers/openai-compatible",
      "settings": {
        "baseURL": "${baseUrl}"
      },
      "models": {
        "${model}": { "name": "${model}" }
      }
    }
  },
  "model": "appwrite/${model}"
}`,
      },
      {
        label: 'Terminal',
        language: 'bash',
        code: `# OpenCode reads the key from this variable, named in "env".
export APPWRITE_API_KEY=${KEY}
opencode`,
      },
    ],
  },
  {
    id: 'continue',
    name: 'Continue',
    category: 'tool',
    openaiCompatible: true,
    sendsTools: true,
    docsUrl:
      'https://docs.continue.dev/customize/model-providers/top-level/openai',
    files: ({ baseUrl, model }) => [
      {
        label: 'config.yaml',
        language: 'yaml',
        path: '~/.continue/config.yaml',
        code: `name: My Config
version: 0.0.1
schema: v1
models:
  - name: Appwrite
    provider: openai
    model: ${model}
    apiBase: ${baseUrl}
    apiKey: ${KEY}
    useResponsesApi: false
    roles:
      - chat
      - edit
      - apply
    capabilities:
      - tool_use`,
      },
    ],
  },
  {
    id: 'cline',
    name: 'Cline',
    category: 'tool',
    openaiCompatible: true,
    sendsTools: true,
    docsUrl: 'https://docs.cline.bot/provider-config/openai-compatible',
    files: ({ baseUrl, model }) => [
      {
        label: 'Settings',
        language: 'plaintext',
        code: `1. Open the Cline settings.
2. API Provider: OpenAI Compatible
3. Base URL: ${baseUrl}
4. API Key: ${KEY}
5. Model ID: ${model}`,
      },
    ],
  },
  {
    id: 'zed',
    name: 'Zed',
    category: 'tool',
    openaiCompatible: true,
    sendsTools: true,
    docsUrl: 'https://zed.dev/docs/ai/use-api-access#openai-compatible',
    files: ({ baseUrl, model, contextTokens }) => [
      {
        label: 'settings.json',
        language: 'json',
        path: '~/.config/zed/settings.json',
        code: `{
  "language_models": {
    "openai_compatible": {
      "appwrite": {
        "api_url": "${baseUrl}",
        "available_models": [
          {
            "name": "${model}",
            "display_name": "${model}",
            "max_tokens": ${contextTokens ?? AI_CONNECT_FALLBACK_CONTEXT_TOKENS}
          }
        ]
      }
    }
  }
}`,
      },
      {
        label: 'Terminal',
        language: 'bash',
        code: `# Zed reads the key from this variable or from its provider settings,
# never from settings.json. There, max_tokens is the model's context window.
export APPWRITE_API_KEY=${KEY}`,
      },
    ],
  },
  {
    id: 'aider',
    name: 'Aider',
    category: 'tool',
    openaiCompatible: true,
    docsUrl: 'https://aider.chat/docs/llms/openai-compat.html',
    files: ({ baseUrl, model }) => [
      {
        label: 'Terminal',
        language: 'bash',
        code: `export OPENAI_API_BASE=${baseUrl}
export OPENAI_API_KEY=${KEY}
aider --model openai/${model}`,
      },
    ],
  },
  {
    id: 'librechat',
    name: 'LibreChat',
    category: 'tool',
    openaiCompatible: true,
    docsUrl: 'https://www.librechat.ai/docs/quick_start/custom_endpoints',
    files: ({ baseUrl, model }) => [
      {
        label: 'librechat.yaml',
        language: 'yaml',
        code: `version: 1.3.19
endpoints:
  custom:
    - name: 'Appwrite'
      apiKey: '\${APPWRITE_API_KEY}'
      baseURL: '${baseUrl}'
      models:
        default: ['${model}']
        fetch: true
      titleConvo: true
      titleModel: '${model}'
      modelDisplayLabel: 'Appwrite'`,
      },
      {
        label: '.env',
        language: 'env',
        code: `APPWRITE_API_KEY=${KEY}`,
      },
    ],
  },
  {
    id: 'open-webui',
    name: 'Open WebUI',
    category: 'tool',
    openaiCompatible: true,
    docsUrl:
      'https://docs.openwebui.com/getting-started/quick-start/connect-a-provider/starting-with-openai-compatible/',
    files: ({ baseUrl, model }) => [
      {
        label: 'Settings',
        language: 'plaintext',
        code: `1. Open Settings > Connections (admin section) and click +.
2. Choose OpenAI-Compatible (Chat Completions).
3. URL: ${baseUrl}
4. API Key: ${KEY}
5. Model IDs: ${model} (optional, leave empty to detect models)
6. Click Verify Connection, then Save.`,
      },
    ],
  },
  {
    id: 'n8n',
    name: 'n8n',
    category: 'tool',
    openaiCompatible: true,
    docsUrl:
      'https://docs.n8n.io/integrations/builtin/credentials/custommodelendpoint/',
    files: ({ baseUrl, model }) => [
      {
        label: 'Settings',
        language: 'plaintext',
        code: `1. Create a credential of the type "Custom Model Endpoint".
   Authentication: Bearer Token
   Base URL: ${baseUrl}
   API Key: ${KEY}
2. Add the node "Custom Endpoint Chat Model" with this credential.
   Model: By ID = ${model}
   API Format: Chat Completions

The credential needs n8n 2.47.0 or 3.1.0 and later.`,
      },
    ],
  },
  {
    id: 'goose',
    name: 'Goose',
    category: 'tool',
    openaiCompatible: true,
    sendsTools: true,
    docsUrl: 'https://goose-docs.ai/docs/getting-started/providers/',
    files: ({ baseUrl, model, contextTokens }) => [
      {
        label: 'appwrite.json',
        language: 'json',
        path: '~/.config/goose/custom_providers/appwrite.json',
        code: `{
  "name": "appwrite",
  "engine": "openai",
  "display_name": "Appwrite",
  "description": "Appwrite AI",
  "api_key_env": "APPWRITE_API_KEY",
  "base_url": "${baseUrl}/chat/completions",
  "models": [
    {
      "name": "${model}",
      "context_limit": ${contextTokens ?? AI_CONNECT_FALLBACK_CONTEXT_TOKENS}
    }
  ],
  "supports_streaming": true,
  "requires_auth": true
}`,
      },
      {
        label: 'Terminal',
        language: 'bash',
        code: `export APPWRITE_API_KEY="${KEY}"
goose session --provider appwrite --model ${model}`,
      },
    ],
  },
  {
    id: 'jan',
    name: 'Jan',
    category: 'tool',
    openaiCompatible: true,
    docsUrl: 'https://docs.jan.ai/desktop/remote-models/custom-endpoint',
    files: ({ baseUrl, model }) => [
      {
        label: 'Settings',
        language: 'plaintext',
        code: `1. Open Settings > Model Providers > Add Provider.
2. API format: OpenAI-compatible
3. Provider name: Appwrite
4. Base URL: ${baseUrl}
5. API key: ${KEY}
6. Click Create.
7. If the model is not listed, add ${model} in the provider's Models section.`,
      },
    ],
  },
]

/** Every entry, SDKs first, in the order the dialog lists them. */
export const AI_CONNECT_ENTRIES: AIConnectEntry[] = [
  ...SDK_ENTRIES,
  ...TOOL_ENTRIES,
]

export function getAIConnectEntries(
  category: AIConnectCategory,
): AIConnectEntry[] {
  return AI_CONNECT_ENTRIES.filter((entry) => entry.category === category)
}

export function getAIConnectEntry(
  id: string | null | undefined,
): AIConnectEntry | undefined {
  return AI_CONNECT_ENTRIES.find((entry) => entry.id === id)
}

/** The package manager a language starts on, as the SDK tab picks it. */
export function getAIConnectDefaultPackageManager(languageId: string): string {
  return PACKAGE_MANAGER_OPTIONS[languageId]?.[0]?.id ?? ''
}

export type AIConnectPromptInput = {
  projectId: string
  projectName?: string
  endpoint: string
  /** The SDK or tool, such as `appwrite`. */
  entryId: string
  /** The language of an entry picked per language, such as `node`. */
  languageId?: string
  /** Defaults to the language's first package manager. */
  packageManagerId?: string
  /** Model to call, as `<providerId>/<model>`. */
  model: string
  /** The model's context window, in tokens, when the model says. */
  contextTokens?: number | null
}

/**
 * The prompt "Copy prompt" hands to a coding agent, built as the SDK tab's.
 * The Connect dialog's AI tab and a model's drawer both copy it, so the same
 * choices give the same text.
 */
export function buildAIConnectPrompt(input: AIConnectPromptInput): string {
  const entry = getAIConnectEntry(input.entryId) ?? AI_CONNECT_ENTRIES[0]
  const baseUrl = getAIOpenAICompatibleBaseUrl(input.endpoint, input.projectId)
  const ctx: AIConnectContext = {
    endpoint: input.endpoint,
    projectId: input.projectId,
    baseUrl,
    model: input.model,
    contextTokens: input.contextTokens,
  }
  const samples = entry.sdks?.(ctx) ?? []
  const sample =
    samples.find((item) => item.id === input.languageId) ?? samples[0]
  const packageManagers = sample ? PACKAGE_MANAGER_OPTIONS[sample.id] : null
  const packageManagerId =
    sample &&
    (input.packageManagerId ?? getAIConnectDefaultPackageManager(sample.id))
  const install = sample
    ? getInstallInstructions(sample.id, packageManagerId || '')
    : null
  const files = sample ? getAISDKFiles(sample) : entry.files(ctx)

  return buildConnectSdkPrompt({
    projectId: input.projectId,
    projectName: input.projectName,
    endpoint: input.endpoint,
    sdkLabel: sample ? `${entry.name}, ${sample.label}` : entry.name,
    packageManagerLabel: packageManagers?.find(
      (pm) => pm.id === packageManagerId,
    )?.label,
    installTitle: install?.title,
    installOptions: install?.options ?? [],
    codeFiles: files.map((file) => ({
      label: file.path ?? file.label,
      code: file.code,
      language: file.language,
    })),
    intro:
      entry.category === 'sdk'
        ? [
            'Call AI models from this app through Appwrite, using the setup below.',
            install
              ? 'Apply the install step and use the code with the exact contents shown.'
              : 'Use the code with the exact contents shown.',
          ]
        : [
            `Set up ${entry.name} to call AI models through Appwrite, using the steps below.`,
            'Apply each step with the exact contents shown.',
          ],
    details: [
      `- Model: \`${input.model}\``,
      ...(entry.openaiCompatible ? [`- Base URL: \`${baseUrl}\``] : []),
    ],
    filesTitle: entry.category === 'sdk' ? 'Code' : 'Setup',
    notes: [
      `- Replace \`${AI_CONNECT_API_KEY_PLACEHOLDER}\` with an Appwrite API key that has the \`ai.generations.write\` scope. Keep it secret (do not commit it).`,
      entry.openaiCompatible
        ? '- The key is sent as `Authorization: Bearer`.'
        : '- Models of your own providers are named with the provider ID in front: `<providerId>/<model>`.',
      ...(entry.docsUrl ? [`- ${entry.name} docs: ${entry.docsUrl}`] : []),
    ],
  })
}

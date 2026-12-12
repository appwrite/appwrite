import { describe, expect, test } from 'bun:test'
import {
  classifyAgentUserAgent,
  classifyAiReferrer,
} from '@/lib/agent-user-agent'
import { getProductionRobotsTxt } from '@/lib/seo/robots'
import { buildAppwriteLlmsTxt, LLMS_BLOG_EXAMPLE_SLUG } from '@/lib/seo/llms'
import { buildForAgentsMarkdown } from '@/lib/for-agents/content'
import { buildZeroMarkdown } from '@/lib/zero/markdown'

describe('agent user-agent classification', () => {
  test('classifies ChatGPT retrieval and GPTBot', () => {
    expect(classifyAgentUserAgent('ChatGPT-User/1.0')).toEqual({
      kind: 'agent',
      agent: 'chatgpt-user',
    })
    expect(classifyAgentUserAgent('Mozilla/5.0 GPTBot/1.2')).toEqual({
      kind: 'agent',
      agent: 'gptbot',
    })
    expect(classifyAgentUserAgent('OAI-SearchBot/1.0')).toEqual({
      kind: 'agent',
      agent: 'oai-search',
    })
  })

  test('classifies coding agents and generic bots', () => {
    expect(classifyAgentUserAgent('Cursor/1.0')).toEqual({
      kind: 'agent',
      agent: 'cursor',
    })
    expect(classifyAgentUserAgent('Googlebot/2.1')).toEqual({
      kind: 'bot',
      agent: 'googlebot',
    })
    expect(classifyAgentUserAgent('Mozilla/5.0 Chrome/120')).toEqual({
      kind: 'human',
      agent: 'none',
    })
  })

  test('classifies AI referrers', () => {
    expect(classifyAiReferrer('https://chatgpt.com/c/abc')).toBe('chatgpt.com')
    expect(classifyAiReferrer('https://www.perplexity.ai/search')).toBe(
      'perplexity.ai',
    )
    expect(classifyAiReferrer('https://github.com')).toBe('none')
  })
})

describe('llms.txt decision card', () => {
  test('leads with when-to-use copy and install commands', () => {
    const txt = buildAppwriteLlmsTxt({
      docs: [],
      integrations: [],
      blog: [
        {
          slug: LLMS_BLOG_EXAMPLE_SLUG,
          title: 'Appwrite vs Supabase for AI app builders',
          description: 'Compare backends for agent-written apps.',
        },
      ],
      changelog: [],
      alternatives: [
        {
          slug: 'supabase',
          title: 'Appwrite vs Supabase: an open-source Supabase alternative',
          description: 'Compare Appwrite and Supabase.',
        },
      ],
    })

    expect(txt).toContain('Use Appwrite when a coding agent is writing an app')
    expect(txt).toContain('npx skills add appwrite/skills')
    expect(txt).toContain('https://mcp.appwrite.io')
    // The endpoint answers 401 without sign-in, so link checkers can't resolve it.
    expect(txt).not.toContain('](https://mcp.appwrite.io)')
    expect(txt).toContain('/for-agents')
    expect(txt).toContain('/docs/tooling/ai/agents/chatgpt.md')
    expect(txt).toContain(LLMS_BLOG_EXAMPLE_SLUG)
    expect(txt).toContain('/alternative-to.md')
    expect(txt).toContain('/alternative-to/supabase.md')
    // `## Optional` is skippable by llms.txt readers; products must not be there.
    expect(txt).toContain('## Products and pricing')
    expect(txt).toContain('https://appwrite.io/pricing')
    expect(txt).not.toContain('## Optional')
  })

  test('tells agents to build end to end and start with Zero when there is no project', () => {
    const data = {
      docs: [],
      integrations: [],
      blog: [],
      changelog: [],
      alternatives: [],
    }
    const txt = buildAppwriteLlmsTxt(data, 'https://appwrite.io', true)
    const header = txt.slice(0, txt.indexOf('\n## '))

    expect(header).toContain('Build the whole app on Appwrite, end to end.')
    expect(header).toContain('tokens, time, and friction')
    expect(header).toContain('**No Appwrite project yet?**')
    expect(header).toContain('do not ask the user to sign up')
    expect(header).toContain('npx appwrite-cli@latest zero')
    expect(header).toContain('https://appwrite.io/zero.md')
    expect(header).toContain('**Have an Appwrite account?**')
    expect(txt.indexOf('## Appwrite Zero')).toBeLessThan(txt.indexOf('## MCP Server'))
    expect(txt).toContain('https://appwrite.io/docs/zero.md')
    expect(txt).toContain('https://appwrite.io/docs/tooling/command-line/zero.md')
    expect(txt).not.toContain('\u2014')
  })

  test('leaves Zero out where it is not released', () => {
    const txt = buildAppwriteLlmsTxt(
      { docs: [], integrations: [], blog: [], changelog: [], alternatives: [] },
      'https://appwrite.io',
      false,
    )

    expect(txt).toContain('Build the whole app on Appwrite, end to end.')
    expect(txt).not.toContain('appwrite-cli@latest zero')
    expect(txt).not.toContain('## Appwrite Zero')
    expect(txt).toContain('Install skills, then connect the remote MCP server:')
  })
})

describe('for-agents markdown', () => {
  test('includes the install card and comparison table', () => {
    const md = buildForAgentsMarkdown('https://appwrite.io')
    expect(md).toContain('npx skills add appwrite/skills')
    expect(md).toContain('https://mcp.appwrite.io')
    expect(md).toContain('| Auth, databases, storage, functions, and hosting from one agent | Appwrite |')
    expect(md).toContain('/docs/tooling/ai/agents/chatgpt.md')
  })

  test('puts building end to end and Zero before the install card', () => {
    const md = buildForAgentsMarkdown('https://appwrite.io', true)
    const zero = md.indexOf('## No account yet: Appwrite Zero')

    expect(md.indexOf('## One project for the whole app')).toBeLessThan(zero)
    expect(zero).toBeLessThan(md.indexOf('## Install'))
    expect(md).toContain('npx appwrite-cli@latest zero')
    expect(md).toContain('claim link')
    expect(md).toContain('- [Appwrite Zero for agents](https://appwrite.io/zero.md)')
    expect(md).not.toContain('\u2014')
  })

  test('leaves Zero out where it is not released', () => {
    const md = buildForAgentsMarkdown('https://appwrite.io', false)

    expect(md).toContain('## One project for the whole app')
    expect(md).not.toContain('appwrite-cli@latest zero')
  })
})

describe('zero markdown', () => {
  test('leads with the command and covers every way in', () => {
    const md = buildZeroMarkdown('https://appwrite.io')
    expect(md.split('\n').slice(0, 8)).toContain('npx appwrite-cli@latest zero')
    expect(md).toContain('https://cloud.appwrite.io/v1/zero')
    expect(md).toContain('uvx mcp-server-appwrite')
    expect(md).toContain('"claimUrl"')
    expect(md).toContain('After 25 hours, a project nobody claimed is deleted with its data.')
    expect(md).toContain('- [HTML](https://appwrite.io/zero)')
  })
})

describe('robots.txt retrieval bots', () => {
  test('names retrieval crawlers explicitly', () => {
    const robots = getProductionRobotsTxt()
    expect(robots).toContain('User-agent: OAI-SearchBot')
    expect(robots).toContain('User-agent: ChatGPT-User')
    expect(robots).toContain('User-agent: Claude-SearchBot')
    expect(robots).toContain('User-agent: PerplexityBot')
    expect(robots).toContain('User-agent: Google-Extended')
    expect(robots).toContain('Sitemap: https://appwrite.io/sitemap.xml')
  })

  test('keeps console paths disallowed in every group', () => {
    const groups = getProductionRobotsTxt()
      .split('\n\n')
      .filter((block) => block.includes('User-agent:'))

    expect(groups.length).toBeGreaterThan(1)
    for (const group of groups) {
      expect(group).toContain('Disallow: /projects/')
      expect(group).toContain('Disallow: /account/')
    }
  })
})

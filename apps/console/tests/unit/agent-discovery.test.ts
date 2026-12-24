import { describe, expect, test } from 'bun:test'
import {
  classifyAgentUserAgent,
  classifyAiReferrer,
} from '@/lib/agent-user-agent'
import { getProductionRobotsTxt } from '@/lib/seo/robots'
import { buildAppwriteLlmsTxt, LLMS_BLOG_EXAMPLE_SLUG } from '@/lib/seo/llms'
import { buildForAgentsMarkdown } from '@/lib/for-agents/content'
import { buildZeroMarkdown } from '@/lib/zero/markdown'

/** Product flags as the Cloud and self-hosted profiles set them. */
const CLOUD = { zero: true, beep: true, analytics: true }
const SELF_HOSTED = { zero: false, beep: false, analytics: false }
const EMPTY_LLMS_DATA = {
  docs: [],
  integrations: [],
  blog: [],
  changelog: [],
  alternatives: [],
}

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
    expect(txt).toContain('## Products: Build')
    expect(txt).toContain('## Pricing')
    expect(txt).toContain('https://appwrite.io/pricing')
    expect(txt).not.toContain('## Optional')
  })

  test('tells agents to build end to end and start with Zero when there is no project', () => {
    const txt = buildAppwriteLlmsTxt(EMPTY_LLMS_DATA, 'https://appwrite.io', CLOUD)
    const header = txt.slice(0, txt.indexOf('\n## '))

    expect(header).toContain('Build the whole app on Appwrite, end to end')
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
      EMPTY_LLMS_DATA,
      'https://appwrite.io',
      SELF_HOSTED,
    )

    expect(txt).toContain('Build the whole app on Appwrite, end to end')
    expect(txt).not.toContain('appwrite-cli@latest zero')
    expect(txt).not.toContain('## Appwrite Zero')
    expect(txt).toContain('Install skills, then connect the remote MCP server:')
  })

  test('lists products from every category and dedicated databases', () => {
    const txt = buildAppwriteLlmsTxt(EMPTY_LLMS_DATA, 'https://appwrite.io', CLOUD)
    const header = txt.slice(0, txt.indexOf('\n## '))
    const build = txt.indexOf('## Products: Build')
    const deploy = txt.indexOf('## Products: Deploy')
    const protect = txt.indexOf('## Products: Observe and protect')

    expect(header).toContain('site hosting and domains')
    expect(header).toContain('monitors, a firewall, and AI code review')
    expect(header).toContain('On Pro and other paid plans')
    expect(header).toContain('managed PostgreSQL and MySQL')
    expect(build).toBeGreaterThan(-1)
    expect(build).toBeLessThan(deploy)
    expect(deploy).toBeLessThan(protect)
    for (const url of [
      'https://appwrite.io/products/videos',
      'https://appwrite.io/docs/products/databases/mysql.md',
      'https://appwrite.io/domains',
      'https://appwrite.io/products/analytics',
      'https://appwrite.io/products/monitors',
      'https://appwrite.io/products/beep',
      'https://appwrite.io/products/firewall',
      'https://appwrite.io/products/reviews',
    ]) {
      expect(txt).toContain(`](${url})`)
    }
  })

  test('lists only released products where Beep and Analytics are off', () => {
    const txt = buildAppwriteLlmsTxt(
      EMPTY_LLMS_DATA,
      'https://appwrite.io',
      SELF_HOSTED,
    )

    expect(txt).toContain('## Products: Protect')
    expect(txt).not.toContain('## Products: Observe and protect')
    expect(txt).toContain('](https://appwrite.io/products/monitors)')
    expect(txt).toContain('](https://appwrite.io/products/reviews)')
    expect(txt).not.toContain('/products/beep')
    expect(txt).not.toContain('/products/analytics')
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
    const md = buildForAgentsMarkdown('https://appwrite.io', CLOUD)
    const zero = md.indexOf('## No account yet: Appwrite Zero')

    expect(md.indexOf('## One project for the whole app')).toBeLessThan(zero)
    expect(zero).toBeLessThan(md.indexOf('## Install'))
    expect(md).toContain('npx appwrite-cli@latest zero')
    expect(md).toContain('claim link')
    expect(md).toContain('- [Appwrite Zero for agents](https://appwrite.io/zero.md)')
    expect(md).not.toContain('\u2014')
  })

  test('leaves Zero out where it is not released', () => {
    const md = buildForAgentsMarkdown('https://appwrite.io', SELF_HOSTED)

    expect(md).toContain('## One project for the whole app')
    expect(md).not.toContain('appwrite-cli@latest zero')
    expect(md).not.toContain('/products/beep')
  })

  test('lists every product category and dedicated databases', () => {
    const md = buildForAgentsMarkdown('https://appwrite.io', CLOUD)
    const products = md.indexOf('## Products')

    expect(md.indexOf('On Pro and other paid plans')).toBeLessThan(
      md.indexOf('## No account yet: Appwrite Zero'),
    )
    expect(md.indexOf('## Install')).toBeLessThan(products)
    expect(products).toBeLessThan(md.indexOf('### Build'))
    expect(md.indexOf('### Build')).toBeLessThan(md.indexOf('### Deploy'))
    expect(md.indexOf('### Deploy')).toBeLessThan(md.indexOf('### Observe and protect'))
    expect(md.indexOf('### Observe and protect')).toBeLessThan(
      md.indexOf('## When to pick Appwrite'),
    )
    expect(md).toContain('- [Domains](https://appwrite.io/domains)')
    expect(md).toContain('- [Reviews](https://appwrite.io/products/reviews)')
    expect(md).toContain('- [MySQL](https://appwrite.io/docs/products/databases/mysql.md)')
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

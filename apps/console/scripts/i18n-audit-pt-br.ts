/**
 * Brazilian Portuguese (`pt-br`) translation quality audit.
 * Checks every dictionary entry against the glossary, the known calques, and
 * the parts of a string a translation must carry over (placeholders, markup,
 * spacing, final punctuation), then checks that every `t('...')` literal in
 * `src` has an entry.
 *
 * Usage: bun run i18n:audit:pt-br
 *
 * Exit code 1 when issues are found (for CI). Exit 0 when clean.
 */
import { Glob } from 'bun'
import { readFileSync } from 'fs'
import { join } from 'path'
import ts from 'typescript'

const SRC_DIR = join(import.meta.dirname, '../src')

type AuditRule = {
  id: string
  description: string
  pattern: RegExp
  keyPattern?: RegExp
  keyExclude?: RegExp
}

/** Matches whole words. `\b` treats accented letters as word boundaries. */
function words(source: string): RegExp {
  return new RegExp(`(?<![\\p{L}\\d-])(?:${source})(?![\\p{L}\\d])`, 'iu')
}

const RULES: AuditRule[] = [
  {
    id: 'european-portuguese',
    description: 'European Portuguese word; use the Brazilian one',
    pattern: words(
      'ficheiros?|utilizador(?:es)?|palavras?-passe|ecrãs?|telemóve(?:l|is)|partilh\\p{L}+|aceder|gerir|definições|ligação|ligações|regist(?:o|os|ar)|equipas?|secç(?:ão|ões)|contactos?|descarregar|controlo|planeamento|actual(?:izar|mente)?',
    ),
  },
  {
    id: 'database-wrong-term',
    description: "Database is 'banco de dados', never 'base de dados'",
    pattern: words('bases? de dados'),
  },
  {
    id: 'delete-wrong-term',
    description: "Delete is 'excluir', never 'deletar', 'apagar' or 'eliminar'",
    pattern: words(
      '(?:delet|elimin)(?:ar|ad[oa]s?|ando)|apag(?:ar|ue|ad[oa]s?|ando)',
    ),
    keyPattern: /delet/i,
  },
  {
    id: 'enable-wrong-term',
    description: "Enable and disable are 'ativar' and 'desativar'",
    pattern: words('(?:des|re)?habilit(?:ar|e|ad[oa]s?|ando|a|am)'),
  },
  {
    id: 'deployment-wrong-term',
    description:
      "Deployment is 'deploy', never 'implantação' or 'implementação'",
    pattern: words('implant(?:ar|e|ad[oa]s?|ando|ação|ações)'),
  },
  {
    id: 'deployment-implementation',
    description: "Deployment is 'deploy', never 'implementação'",
    pattern: words('implement(?:ação|ações|ar|ad[oa]s?)'),
    keyPattern: /deploy/i,
    keyExclude: /implement/i,
  },
  {
    id: 'bucket-wrong-term',
    description: "Bucket stays 'bucket', never 'balde'",
    pattern: words('baldes?'),
  },
  {
    id: 'open-source-wrong-term',
    description: "Open source stays 'open source'",
    pattern: words('código aberto'),
  },
  {
    id: 'customize-anglicism',
    description: "Customize is 'personalizar'",
    pattern: words('customiz\\p{L}+'),
    // Customize is a menu name in Grok Build.
    keyExclude: /\bCustomize\b/,
  },
  {
    id: 'successfully-filler',
    description: "Drop 'com sucesso'; the participle already says it",
    pattern: words('com sucesso'),
  },
  {
    id: 'please-filler',
    description: "Drop 'por favor'; start with the verb",
    pattern: words('por favor'),
  },
  {
    id: 'tenant-calque',
    description: "Tenant is 'cliente' or 'organização'",
    pattern: words('inquilinos?|locatári[oa]s?'),
  },
  {
    id: 'social-login-calque',
    description: "Social login is 'OAuth' or 'provedores OAuth'",
    pattern: words('logins? socia(?:l|is)|provedor(?:es)? socia(?:l|is)'),
  },
  {
    id: 'support-calque',
    description:
      "'suportar' is a calque; use 'oferecer suporte a', 'aceitar' or 'funcionar com'",
    pattern: words('suport(?:a|am|ar|ad[oa]s?|ando)'),
  },
  {
    id: 'literal-idiom',
    description: 'English idiom translated word for word',
    pattern: words(
      'fora da caixa|sob o capô|endereç(?:ar|ando) (?:o |um |os )?problemas?|em ordem de|eventualmente|dados de login',
    ),
  },
  {
    id: 'team-wrong-term',
    description: "Team is 'equipe', never 'time'",
    pattern: words('times?(?! ?(?:zone|series|travel))'),
    keyPattern: /\bteams?\b/i,
    keyExclude: /\btimes?\b/i,
  },
  {
    id: 'role-wrong-term',
    description: "Role is 'papel'; 'função' is the Functions product",
    pattern: words('funç(?:ão|ões)'),
    keyPattern: /\broles?\b/i,
    keyExclude: /\bfunctions?\b/i,
  },
  {
    id: 'plan-name-translated',
    description: 'Plan names stay in English',
    pattern: words('planos? (?:gratuito|grátis|profissional|escala|inicial)'),
    keyPattern: /\b(?:Free|Pro|Scale|Start) plan/,
  },
  {
    id: 'english-thousands',
    description: "Thousands use a dot: '1.000', not '1,000'",
    pattern: /(?<![\d,])[1-9]\d{0,2}(?:,\d{3})+(?![\d,])/,
    keyExclude: /`|\{\d|rgba?\(/,
  },
  {
    id: 'english-decimals',
    description: "Decimals use a comma: '1,5 GB', not '1.5 GB'",
    pattern:
      /(?<![\d.])(?!\d{1,3}\.\d{3}(?!\d))\d+\.\d+ ?(?:%|(?:[KMGT]i?B|ms|x|vCPUs?|CPUs?|CU|milhões|milhão|bilhões|mil)(?![\p{L}]))/u,
  },
  {
    id: 'dollar-format',
    description: "Dollar prices are 'US$ 25'",
    pattern: /(?<!US)\$ ?\d|US\$\d/,
    keyPattern: /\$\d/,
    keyExclude: /`/,
  },
  {
    id: 'per-month-suffix',
    description: "'/mo' is '/mês' and '/yr' is '/ano'",
    pattern: /\/(?:mo|yr|month|year)(?![\p{L}])/u,
  },
  {
    id: 'em-dash',
    description: 'No em dashes',
    pattern: /—/,
    keyExclude: /—/,
  },
]

/** Product titles that stay whole in every language. */
const COMPOUND =
  /Appwrite (?:Cloud|Network|Sites|Functions|Databases|Storage|Auth|Messaging|Realtime|Videos|Analytics|Monitors|Firewall|Reviews|Domains|Sandboxes|Rewind|Zero|Beep|Start|Pro|Arena|DNS)(?![\p{L}])/gu

const PARTS: Array<{
  id: string
  description: string
  pattern: RegExp
  allowExtra?: boolean
}> = [
  {
    id: 'placeholder',
    description: 'Placeholders must match the English string',
    pattern: /\{[^{}\s]+\}/g,
  },
  {
    id: 'markup',
    description: 'Tags must match the English string',
    pattern: /<\/?[a-zA-Z][^<>]*>/g,
  },
  {
    id: 'code',
    description: 'Code in backticks must match the English string',
    pattern: /`[^`]+`/g,
  },
  {
    id: 'compound',
    description: "'Appwrite …' product titles stay in English",
    pattern: COMPOUND,
    // 'Appwrite auth' in a sentence may be 'Appwrite Auth' in Portuguese.
    allowExtra: true,
  },
]

function sorted(text: string, pattern: RegExp): string {
  return [...text.matchAll(pattern)]
    .map((match) => match[0])
    .sort()
    .join('\u0000')
}

export type AuditIssue = { id: string; description: string }

/** Every rule a translation breaks. Empty when it is fine. */
export function auditEntry(key: string, value: string): AuditIssue[] {
  const issues: AuditIssue[] = []
  if (!value.trim()) {
    return [{ id: 'empty', description: 'Translation is empty' }]
  }
  for (const rule of RULES) {
    if (rule.keyPattern && !rule.keyPattern.test(key)) continue
    if (rule.keyExclude?.test(key)) continue
    if (rule.pattern.test(value)) issues.push(rule)
  }
  for (const part of PARTS) {
    const expected = sorted(key, part.pattern)
    if (part.allowExtra && !expected) continue
    if (expected !== sorted(value, part.pattern)) issues.push(part)
  }
  // Portuguese has no comma before "e", so ', and' becomes ' e'.
  const start = key.startsWith(', and') ? ' ' : /^\s*/.exec(key)![0]
  if (
    start !== /^\s*/.exec(value)![0] ||
    /\s*$/.exec(key)![0] !== /\s*$/.exec(value)![0]
  ) {
    issues.push({
      id: 'edge-space',
      description: 'Leading and trailing spaces must match the English string',
    })
  }
  const end = (text: string) => /(\.\.\.|…|[.:?])\s*$/.exec(text)?.[1] ?? ''
  // "ex.:" and "por exemplo" stand for "e.g.", and a label that leads into a
  // value may take a colon.
  const free = /\be\.g\.$/.test(key) || (end(key) === '' && end(value) === ':')
  if (!free && end(key) !== end(value)) {
    issues.push({
      id: 'final-punctuation',
      description: 'Final punctuation must match the English string',
    })
  }
  return issues
}

/** English strings passed straight to `t()` or `translate()`. */
function translatedLiterals(): Map<string, string> {
  const found = new Map<string, string>()
  for (const path of new Glob('**/*.{ts,tsx}').scanSync(SRC_DIR)) {
    if (path.startsWith('lib/i18n/') || path.startsWith('content/')) continue
    const text = readFileSync(join(SRC_DIR, path), 'utf8')
    if (!/\b(?:t|translate)\(/.test(text)) continue
    const source = ts.createSourceFile(
      path,
      text,
      ts.ScriptTarget.Latest,
      true,
      path.endsWith('x') ? ts.ScriptKind.TSX : ts.ScriptKind.TS,
    )
    const collect = (node: ts.Expression): void => {
      if (ts.isStringLiteralLike(node)) {
        if (/[A-Za-z]{2}/.test(node.text) && !found.has(node.text)) {
          const { line } = source.getLineAndCharacterOfPosition(node.getStart())
          found.set(node.text, `${path}:${line + 1}`)
        }
      } else if (ts.isConditionalExpression(node)) {
        collect(node.whenTrue)
        collect(node.whenFalse)
      } else if (
        ts.isParenthesizedExpression(node) ||
        ts.isAsExpression(node)
      ) {
        collect(node.expression)
      } else if (
        ts.isBinaryExpression(node) &&
        (node.operatorToken.kind === ts.SyntaxKind.QuestionQuestionToken ||
          node.operatorToken.kind === ts.SyntaxKind.BarBarToken)
      ) {
        collect(node.left)
        collect(node.right)
      }
    }
    const visit = (node: ts.Node): void => {
      if (
        ts.isCallExpression(node) &&
        ts.isIdentifier(node.expression) &&
        (node.expression.text === 't' ||
          node.expression.text === 'translate') &&
        node.arguments[0]
      ) {
        collect(node.arguments[0])
      }
      ts.forEachChild(node, visit)
    }
    visit(source)
  }
  return found
}

if (import.meta.main) {
  const { ptBrDictionary } = await import('../src/lib/i18n/dictionaries/pt-br')
  let count = 0
  for (const [key, value] of Object.entries(ptBrDictionary)) {
    for (const issue of auditEntry(key, value)) {
      count += 1
      console.error(
        `[${issue.id}] ${issue.description}\n  key: ${JSON.stringify(key)}\n  value: ${JSON.stringify(value)}\n`,
      )
    }
  }
  for (const [key, location] of translatedLiterals()) {
    if (key in ptBrDictionary) continue
    count += 1
    console.error(`[missing] src/${location}\n  key: ${JSON.stringify(key)}\n`)
  }
  if (count > 0) {
    console.error(`i18n audit (pt-br): ${count} issue(s)`)
    process.exit(1)
  }
  console.log('i18n audit (pt-br): no issues found')
}

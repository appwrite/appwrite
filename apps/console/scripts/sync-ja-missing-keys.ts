/**
 * Add missing dictionary keys from he to ja, including unquoted identifier keys.
 * Uses runtime imports for accurate key sets. New entries use English key as placeholder.
 *
 * Usage: bun run scripts/sync-ja-missing-keys.ts
 */
import { writeFileSync, readFileSync } from 'fs'
import { join } from 'path'

const JA_DIR = join(import.meta.dirname, '../src/lib/i18n/dictionaries/ja')

function escapeKey(key: string): string {
  if (/^[A-Za-z_][A-Za-z0-9_]*$/.test(key)) return key
  if (key.includes("'") && !key.includes('"')) {
    return `"${key.replace(/\\/g, '\\\\').replace(/"/g, '\\"')}"`
  }
  return `'${key.replace(/\\/g, '\\\\').replace(/'/g, "\\'")}'`
}

function formatValue(value: string): string {
  // Always quote values so reserved words (for, or, of, etc.) stay valid.
  if (value.includes("'") && !value.includes('"')) {
    return `"${value.replace(/\\/g, '\\\\').replace(/"/g, '\\"')}"`
  }
  return `'${value.replace(/\\/g, '\\\\').replace(/'/g, "\\'")}'`
}

async function main() {
  const dictionaries = [
    {
      file: 'account-global.ts',
      heDict: (
        await import('../src/lib/i18n/dictionaries/he/account-global.ts')
      ).heAccountGlobalDictionary,
      jaDict: (
        await import('../src/lib/i18n/dictionaries/ja/account-global.ts')
      ).jaAccountGlobalDictionary,
    },
    {
      file: 'auth-storage.ts',
      heDict: (await import('../src/lib/i18n/dictionaries/he/auth-storage.ts'))
        .heAuthStorageDictionary,
      jaDict: (await import('../src/lib/i18n/dictionaries/ja/auth-storage.ts'))
        .jaAuthStorageDictionary,
    },
    {
      file: 'databases.ts',
      heDict: (await import('../src/lib/i18n/dictionaries/he/databases.ts'))
        .heDatabasesDictionary,
      jaDict: (await import('../src/lib/i18n/dictionaries/ja/databases.ts'))
        .jaDatabasesDictionary,
    },
    {
      file: 'functions.ts',
      heDict: (await import('../src/lib/i18n/dictionaries/he/functions.ts'))
        .heFunctionsDictionary,
      jaDict: (await import('../src/lib/i18n/dictionaries/ja/functions.ts'))
        .jaFunctionsDictionary,
    },
    {
      file: 'marketing.ts',
      heDict: (await import('../src/lib/i18n/dictionaries/he/marketing.ts'))
        .heMarketingDictionary,
      jaDict: (await import('../src/lib/i18n/dictionaries/ja/marketing.ts'))
        .jaMarketingDictionary,
    },
    {
      file: 'organizations.ts',
      heDict: (await import('../src/lib/i18n/dictionaries/he/organizations.ts'))
        .heOrganizationsDictionary,
      jaDict: (await import('../src/lib/i18n/dictionaries/ja/organizations.ts'))
        .jaOrganizationsDictionary,
    },
    {
      file: 'pricing.ts',
      heDict: (await import('../src/lib/i18n/dictionaries/he/pricing.ts'))
        .hePricingDictionary,
      jaDict: (await import('../src/lib/i18n/dictionaries/ja/pricing.ts'))
        .jaPricingDictionary,
    },
    {
      file: 'product-pages.ts',
      heDict: (await import('../src/lib/i18n/dictionaries/he/product-pages.ts'))
        .heProductPagesDictionary,
      jaDict: (await import('../src/lib/i18n/dictionaries/ja/product-pages.ts'))
        .jaProductPagesDictionary,
    },
    {
      file: 'project-misc.ts',
      heDict: (await import('../src/lib/i18n/dictionaries/he/project-misc.ts'))
        .heProjectMiscDictionary,
      jaDict: (await import('../src/lib/i18n/dictionaries/ja/project-misc.ts'))
        .jaProjectMiscDictionary,
    },
    {
      file: 'shared-ui.ts',
      heDict: (await import('../src/lib/i18n/dictionaries/he/shared-ui.ts'))
        .heSharedUiDictionary,
      jaDict: (await import('../src/lib/i18n/dictionaries/ja/shared-ui.ts'))
        .jaSharedUiDictionary,
    },
    {
      file: 'sites.ts',
      heDict: (await import('../src/lib/i18n/dictionaries/he/sites.ts'))
        .heSitesDictionary,
      jaDict: (await import('../src/lib/i18n/dictionaries/ja/sites.ts'))
        .jaSitesDictionary,
    },
  ]

  let totalAdded = 0

  for (const { file, heDict, jaDict } of dictionaries) {
    const missing = Object.keys(heDict).filter((k) => !(k in jaDict))
    if (missing.length === 0) continue

    const jaPath = join(JA_DIR, file)
    let jaContent = readFileSync(jaPath, 'utf8')
    const insertLines = missing.map(
      (key) => `  ${escapeKey(key)}: ${formatValue(key)},`,
    )
    jaContent = jaContent.replace(/\n}\s*$/, `\n${insertLines.join('\n')}\n}\n`)
    writeFileSync(jaPath, jaContent)
    totalAdded += missing.length
    console.log(`${file}: added ${missing.length} keys`)
  }

  console.log(`Total added: ${totalAdded}`)
}

main()

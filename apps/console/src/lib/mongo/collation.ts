/**
 * Collation locales MongoDB accepts, from its "Collation Locales and Default
 * Parameters" reference. Any other `locale` makes the command fail, so the
 * Console offers this list instead of free text. `simple`, binary comparison,
 * is the default and is what an empty choice means.
 *
 * A variant (`de@collation=phonebook`) changes the sort order within a
 * language; its name is ICU's own and is shown as is.
 */
const LOCALES: [code: string, language: string][] = [
  ['af', 'Afrikaans'],
  ['sq', 'Albanian'],
  ['am', 'Amharic'],
  ['ar', 'Arabic'],
  ['ar@collation=compat', 'Arabic'],
  ['hy', 'Armenian'],
  ['as', 'Assamese'],
  ['az', 'Azeri'],
  ['az@collation=search', 'Azeri'],
  ['bn', 'Bengali'],
  ['be', 'Belarusian'],
  ['bn@collation=traditional', 'Bengali'],
  ['bs', 'Bosnian'],
  ['bs@collation=search', 'Bosnian'],
  ['bs_Cyrl', 'Bosnian (Cyrillic)'],
  ['bg', 'Bulgarian'],
  ['my', 'Burmese'],
  ['ca', 'Catalan'],
  ['ca@collation=search', 'Catalan'],
  ['chr', 'Cherokee'],
  ['zh', 'Chinese'],
  ['zh@collation=big5han', 'Chinese'],
  ['zh@collation=gb2312han', 'Chinese'],
  ['zh@collation=unihan', 'Chinese'],
  ['zh@collation=zhuyin', 'Chinese'],
  ['zh_Hant', 'Chinese (Traditional)'],
  ['hr', 'Croatian'],
  ['hr@collation=search', 'Croatian'],
  ['cs', 'Czech'],
  ['cs@collation=search', 'Czech'],
  ['da', 'Danish'],
  ['da@collation=search', 'Danish'],
  ['nl', 'Dutch'],
  ['dz', 'Dzongkha'],
  ['en', 'English'],
  ['en_US', 'English (United States)'],
  ['en_US_POSIX', 'English (United States, Computer)'],
  ['eo', 'Esperanto'],
  ['et', 'Estonian'],
  ['ee', 'Ewe'],
  ['fo', 'Faroese'],
  ['fo@collation=search', 'Faroese'],
  ['fil', 'Filipino'],
  ['fi', 'Finnish'],
  ['fi@collation=search', 'Finnish'],
  ['fi@collation=traditional', 'Finnish'],
  ['fr', 'French'],
  ['fr_CA', 'French (Canada)'],
  ['gl', 'Galician'],
  ['gl@collation=search', 'Galician'],
  ['ka', 'Georgian'],
  ['de', 'German'],
  ['de@collation=search', 'German'],
  ['de@collation=eor', 'German'],
  ['de@collation=phonebook', 'German'],
  ['de_AT', 'German (Austria)'],
  ['de_AT@collation=phonebook', 'German (Austria)'],
  ['el', 'Greek'],
  ['gu', 'Gujarati'],
  ['ha', 'Hausa'],
  ['haw', 'Hawaiian'],
  ['he', 'Hebrew'],
  ['he@collation=search', 'Hebrew'],
  ['hi', 'Hindi'],
  ['hu', 'Hungarian'],
  ['is', 'Icelandic'],
  ['is@collation=search', 'Icelandic'],
  ['ig', 'Igbo'],
  ['smn', 'Inari Sami'],
  ['smn@collation=search', 'Inari Sami'],
  ['id', 'Indonesian'],
  ['ga', 'Irish'],
  ['it', 'Italian'],
  ['ja', 'Japanese'],
  ['ja@collation=unihan', 'Japanese'],
  ['kl', 'Kalaallisut'],
  ['kl@collation=search', 'Kalaallisut'],
  ['kn', 'Kannada'],
  ['kn@collation=traditional', 'Kannada'],
  ['kk', 'Kazakh'],
  ['km', 'Khmer'],
  ['kok', 'Konkani'],
  ['ko', 'Korean'],
  ['ko@collation=search', 'Korean'],
  ['ko@collation=searchjl', 'Korean'],
  ['ko@collation=unihan', 'Korean'],
  ['ky', 'Kyrgyz'],
  ['lkt', 'Lakota'],
  ['lo', 'Lao'],
  ['lv', 'Latvian'],
  ['ln', 'Lingala'],
  ['ln@collation=phonetic', 'Lingala'],
  ['lt', 'Lithuanian'],
  ['dsb', 'Lower Sorbian'],
  ['lb', 'Luxembourgish'],
  ['mk', 'Macedonian'],
  ['ms', 'Malay'],
  ['ml', 'Malayalam'],
  ['mt', 'Maltese'],
  ['mr', 'Marathi'],
  ['mn', 'Mongolian'],
  ['ne', 'Nepali'],
  ['se', 'Northern Sami'],
  ['se@collation=search', 'Northern Sami'],
  ['nb', 'Norwegian Bokmål'],
  ['nb@collation=search', 'Norwegian Bokmål'],
  ['nn', 'Norwegian Nynorsk'],
  ['nn@collation=search', 'Norwegian Nynorsk'],
  ['or', 'Oriya'],
  ['om', 'Oromo'],
  ['ps', 'Pashto'],
  ['fa', 'Persian'],
  ['fa_AF', 'Persian (Afghanistan)'],
  ['pl', 'Polish'],
  ['pt', 'Portuguese'],
  ['pa', 'Punjabi'],
  ['ro', 'Romanian'],
  ['ru', 'Russian'],
  ['sr', 'Serbian'],
  ['sr_Latn', 'Serbian (Latin)'],
  ['sr_Latn@collation=search', 'Serbian (Latin)'],
  ['si', 'Sinhala'],
  ['si@collation=dictionary', 'Sinhala'],
  ['sk', 'Slovak'],
  ['sk@collation=search', 'Slovak'],
  ['sl', 'Slovenian'],
  ['es', 'Spanish'],
  ['es@collation=search', 'Spanish'],
  ['es@collation=traditional', 'Spanish'],
  ['sw', 'Swahili'],
  ['sv', 'Swedish'],
  ['sv@collation=search', 'Swedish'],
  ['ta', 'Tamil'],
  ['te', 'Telugu'],
  ['th', 'Thai'],
  ['bo', 'Tibetan'],
  ['to', 'Tongan'],
  ['tr', 'Turkish'],
  ['tr@collation=search', 'Turkish'],
  ['uk', 'Ukrainian'],
  ['hsb', 'Upper Sorbian'],
  ['ur', 'Urdu'],
  ['ug', 'Uyghur'],
  ['vi', 'Vietnamese'],
  ['vi@collation=traditional', 'Vietnamese'],
  ['wae', 'Walser'],
  ['cy', 'Welsh'],
  ['yi', 'Yiddish'],
  ['yi@collation=search', 'Yiddish'],
  ['yo', 'Yoruba'],
  ['zu', 'Zulu'],
]

export type MongoCollationLocale = {
  /** The value MongoDB reads, such as `de_AT@collation=phonebook`. */
  code: string
  /** English name from MongoDB's reference, such as `German (Austria)`. */
  language: string
  /** ICU variant, such as `phonebook`; absent for the default order. */
  variant?: string
}

export const MONGO_COLLATION_LOCALES: MongoCollationLocale[] = LOCALES.map(
  ([code, language]) => {
    const variant = code.split('@collation=')[1]
    return variant ? { code, language, variant } : { code, language }
  },
)

const BY_CODE = new Map(
  MONGO_COLLATION_LOCALES.map((locale) => [locale.code, locale]),
)

export function findMongoCollationLocale(
  code: string,
): MongoCollationLocale | undefined {
  return BY_CODE.get(code)
}

/**
 * The language's name in the Console's language, from the browser's own
 * names; MongoDB's English name where the browser has none.
 */
export function mongoCollationLanguageName(
  locale: MongoCollationLocale,
  displayLanguage: string,
): string {
  if (displayLanguage === 'en') return locale.language
  try {
    const tag = locale.code.split('@')[0].replaceAll('_', '-')
    const name = new Intl.DisplayNames([displayLanguage], {
      type: 'language',
    }).of(tag)
    return name && name !== tag ? name : locale.language
  } catch {
    return locale.language
  }
}

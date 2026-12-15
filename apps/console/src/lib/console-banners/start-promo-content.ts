import {
  START_DECEMBER_PROMO_BANNER_ID,
  START_EXPANSION_PROMO_BANNER_ID,
  START_PROMO_BANNER_ID,
} from '@/lib/console-banners/catalog'
import type { StartPlanEligibleCountry } from '@/lib/pricing/start-plan'
import { isStartPlanEligibleCountry, normalizeCountryCode } from '@/lib/pricing/start-plan'

export type StartPromoBannerContent = {
  /** Catalog banner that schedules and dismisses this country's promo. */
  bannerId: string
  headline: string
  subline: string
  /** Landmark line art in the Taj style, shown at the start of the banner. */
  imageSrc: string
}

const START_PROMO_CONTENT: Record<StartPlanEligibleCountry, StartPromoBannerContent> =
  {
    IN: {
      bannerId: START_PROMO_BANNER_ID,
      headline: 'Namaste India',
      subline: 'Appwrite Start, a plan built for Indian developers.',
      imageSrc: '/images/console/banners/start-promo-taj.svg',
    },
    NP: {
      bannerId: START_PROMO_BANNER_ID,
      headline: 'Namaste Nepal',
      subline: 'Appwrite Start, a plan built for Nepali developers.',
      imageSrc: '/images/console/banners/start-promo-boudha.svg',
    },
    NG: {
      bannerId: START_PROMO_BANNER_ID,
      headline: 'How far, Nigeria',
      subline: 'Appwrite Start, a plan built for Nigerian developers.',
      imageSrc: '/images/console/banners/start-promo-lekki.svg',
    },
    PK: {
      bannerId: START_PROMO_BANNER_ID,
      headline: 'Salaam Pakistan',
      subline: 'Appwrite Start, a plan built for Pakistani developers.',
      imageSrc: '/images/console/banners/start-promo-faisal.svg',
    },
    BD: {
      bannerId: START_EXPANSION_PROMO_BANNER_ID,
      headline: 'Salaam Bangladesh',
      subline: 'Appwrite Start, a plan built for Bangladeshi developers.',
      imageSrc: '/images/console/banners/start-promo-shaheed-minar.svg',
    },
    PH: {
      bannerId: START_EXPANSION_PROMO_BANNER_ID,
      headline: 'Mabuhay Philippines',
      subline: 'Appwrite Start, a plan built for Filipino developers.',
      imageSrc: '/images/console/banners/start-promo-rizal.svg',
    },
    EG: {
      bannerId: START_EXPANSION_PROMO_BANNER_ID,
      headline: 'Ahlan Egypt',
      subline: 'Appwrite Start, a plan built for Egyptian developers.',
      imageSrc: '/images/console/banners/start-promo-giza.svg',
    },
    KE: {
      bannerId: START_EXPANSION_PROMO_BANNER_ID,
      headline: 'Jambo Kenya',
      subline: 'Appwrite Start, a plan built for Kenyan developers.',
      imageSrc: '/images/console/banners/start-promo-kicc.svg',
    },
    VN: {
      bannerId: START_EXPANSION_PROMO_BANNER_ID,
      headline: 'Xin chào Vietnam',
      subline: 'Appwrite Start, a plan built for Vietnamese developers.',
      imageSrc: '/images/console/banners/start-promo-one-pillar.svg',
    },
    DZ: {
      bannerId: START_EXPANSION_PROMO_BANNER_ID,
      headline: 'Salam Algeria',
      subline: 'Appwrite Start, a plan built for Algerian developers.',
      imageSrc: '/images/console/banners/start-promo-maqam.svg',
    },
    MA: {
      bannerId: START_EXPANSION_PROMO_BANNER_ID,
      headline: 'Marhaba Morocco',
      subline: 'Appwrite Start, a plan built for Moroccan developers.',
      imageSrc: '/images/console/banners/start-promo-koutoubia.svg',
    },
    LK: {
      bannerId: START_EXPANSION_PROMO_BANNER_ID,
      headline: 'Ayubowan Sri Lanka',
      subline: 'Appwrite Start, a plan built for Sri Lankan developers.',
      imageSrc: '/images/console/banners/start-promo-lotus-tower.svg',
    },
    TN: {
      bannerId: START_EXPANSION_PROMO_BANNER_ID,
      headline: 'Aslema Tunisia',
      subline: 'Appwrite Start, a plan built for Tunisian developers.',
      imageSrc: '/images/console/banners/start-promo-el-jem.svg',
    },
    UZ: {
      bannerId: START_EXPANSION_PROMO_BANNER_ID,
      headline: 'Salom Uzbekistan',
      subline: 'Appwrite Start, a plan built for Uzbek developers.',
      imageSrc: '/images/console/banners/start-promo-registan.svg',
    },
    UG: {
      bannerId: START_EXPANSION_PROMO_BANNER_ID,
      headline: 'Oli otya, Uganda',
      subline: 'Appwrite Start, a plan built for Ugandan developers.',
      imageSrc: '/images/console/banners/start-promo-namugongo.svg',
    },
    GH: {
      bannerId: START_EXPANSION_PROMO_BANNER_ID,
      headline: 'Akwaaba Ghana',
      subline: 'Appwrite Start, a plan built for Ghanaian developers.',
      imageSrc: '/images/console/banners/start-promo-black-star.svg',
    },
    KH: {
      bannerId: START_EXPANSION_PROMO_BANNER_ID,
      headline: 'Suostei Cambodia',
      subline: 'Appwrite Start, a plan built for Cambodian developers.',
      imageSrc: '/images/console/banners/start-promo-angkor.svg',
    },
    ET: {
      bannerId: START_EXPANSION_PROMO_BANNER_ID,
      headline: 'Selam Ethiopia',
      subline: 'Appwrite Start, a plan built for Ethiopian developers.',
      imageSrc: '/images/console/banners/start-promo-axum.svg',
    },
    TZ: {
      bannerId: START_EXPANSION_PROMO_BANNER_ID,
      headline: 'Karibu Tanzania',
      subline: 'Appwrite Start, a plan built for Tanzanian developers.',
      imageSrc: '/images/console/banners/start-promo-kilimanjaro.svg',
    },
    ID: {
      bannerId: START_DECEMBER_PROMO_BANNER_ID,
      headline: 'Halo Indonesia',
      subline: 'Appwrite Start, a plan built for Indonesian developers.',
      imageSrc: '/images/console/banners/start-promo-borobudur.svg',
    },
    CM: {
      bannerId: START_DECEMBER_PROMO_BANNER_ID,
      headline: 'Bonjour Cameroon',
      subline: 'Appwrite Start, a plan built for Cameroonian developers.',
      imageSrc: '/images/console/banners/start-promo-bandjoun.svg',
    },
    CI: {
      bannerId: START_DECEMBER_PROMO_BANNER_ID,
      headline: "Akwaba Côte d'Ivoire",
      subline: 'Appwrite Start, a plan built for Ivorian developers.',
      imageSrc: '/images/console/banners/start-promo-yamoussoukro.svg',
    },
    SN: {
      bannerId: START_DECEMBER_PROMO_BANNER_ID,
      headline: 'Nanga def, Senegal',
      subline: 'Appwrite Start, a plan built for Senegalese developers.',
      imageSrc: '/images/console/banners/start-promo-touba.svg',
    },
    BJ: {
      bannerId: START_DECEMBER_PROMO_BANNER_ID,
      headline: 'Salut Benin',
      subline: 'Appwrite Start, a plan built for Beninese developers.',
      imageSrc: '/images/console/banners/start-promo-ganvie.svg',
    },
    TG: {
      bannerId: START_DECEMBER_PROMO_BANNER_ID,
      headline: 'Woezor Togo',
      subline: 'Appwrite Start, a plan built for Togolese developers.',
      imageSrc: '/images/console/banners/start-promo-takienta.svg',
    },
    BF: {
      bannerId: START_DECEMBER_PROMO_BANNER_ID,
      headline: 'Bonjour Burkina Faso',
      subline: 'Appwrite Start, a plan built for Burkinabè developers.',
      imageSrc: '/images/console/banners/start-promo-bobo-dioulasso.svg',
    },
    RW: {
      bannerId: START_DECEMBER_PROMO_BANNER_ID,
      headline: 'Muraho Rwanda',
      subline: 'Appwrite Start, a plan built for Rwandan developers.',
      imageSrc: '/images/console/banners/start-promo-kigali-dome.svg',
    },
    ZM: {
      bannerId: START_DECEMBER_PROMO_BANNER_ID,
      headline: 'Mulishani Zambia',
      subline: 'Appwrite Start, a plan built for Zambian developers.',
      imageSrc: '/images/console/banners/start-promo-mosi-oa-tunya.svg',
    },
    ZW: {
      bannerId: START_DECEMBER_PROMO_BANNER_ID,
      headline: 'Mhoro Zimbabwe',
      subline: 'Appwrite Start, a plan built for Zimbabwean developers.',
      imageSrc: '/images/console/banners/start-promo-great-zimbabwe.svg',
    },
    MW: {
      bannerId: START_DECEMBER_PROMO_BANNER_ID,
      headline: 'Moni Malawi',
      subline: 'Appwrite Start, a plan built for Malawian developers.',
      imageSrc: '/images/console/banners/start-promo-lake-malawi.svg',
    },
    CD: {
      bannerId: START_DECEMBER_PROMO_BANNER_ID,
      headline: 'Mbote DR Congo',
      subline: 'Appwrite Start, a plan built for Congolese developers.',
      imageSrc: '/images/console/banners/start-promo-nyiragongo.svg',
    },
    AO: {
      bannerId: START_DECEMBER_PROMO_BANNER_ID,
      headline: 'Olá Angola',
      subline: 'Appwrite Start, a plan built for Angolan developers.',
      imageSrc: '/images/console/banners/start-promo-neto-memorial.svg',
    },
    MG: {
      bannerId: START_DECEMBER_PROMO_BANNER_ID,
      headline: 'Salama Madagascar',
      subline: 'Appwrite Start, a plan built for Malagasy developers.',
      imageSrc: '/images/console/banners/start-promo-baobabs.svg',
    },
    PE: {
      bannerId: START_DECEMBER_PROMO_BANNER_ID,
      headline: 'Hola Peru',
      subline: 'Appwrite Start, a plan built for Peruvian developers.',
      imageSrc: '/images/console/banners/start-promo-machu-picchu.svg',
    },
    BO: {
      bannerId: START_DECEMBER_PROMO_BANNER_ID,
      headline: 'Hola Bolivia',
      subline: 'Appwrite Start, a plan built for Bolivian developers.',
      imageSrc: '/images/console/banners/start-promo-puerta-del-sol.svg',
    },
    JO: {
      bannerId: START_DECEMBER_PROMO_BANNER_ID,
      headline: 'Marhaba Jordan',
      subline: 'Appwrite Start, a plan built for Jordanian developers.',
      imageSrc: '/images/console/banners/start-promo-petra.svg',
    },
  }

export function resolveStartPromoBannerContent(
  countryCode: string | null | undefined,
): StartPromoBannerContent | null {
  const normalized = normalizeCountryCode(countryCode)
  if (!normalized || !isStartPlanEligibleCountry(normalized)) {
    return null
  }
  return START_PROMO_CONTENT[normalized as StartPlanEligibleCountry] ?? null
}

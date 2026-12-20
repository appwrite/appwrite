import { DistributionFramework } from '@appwrite.io/console'

const FRAMEWORK_DESCRIPTION: Record<DistributionFramework, string> = {
  [DistributionFramework.Flutter]: 'One Dart codebase for iOS and Android.',
  [DistributionFramework.Reactnative]:
    'JavaScript or TypeScript with native iOS and Android builds.',
  [DistributionFramework.Android]:
    'A native Android project built with Gradle.',
  [DistributionFramework.Ios]: 'A native iOS project built with Xcode.',
}

export function frameworkDescription(framework: DistributionFramework): string {
  return FRAMEWORK_DESCRIPTION[framework]
}

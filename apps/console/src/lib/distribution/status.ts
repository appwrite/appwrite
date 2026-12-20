import {
  DistributionArtifactStatus,
  DistributionBuildStatus,
  DistributionCheckSeverity,
  DistributionConnectionStatus,
  DistributionProvider,
  DistributionReleaseStatus,
  DistributionSigningIdentityStatus,
  DistributionSubmissionStatus,
} from '@appwrite.io/console'

export type StatusVariant =
  | 'pending'
  | 'processing'
  | 'success'
  | 'error'
  | 'inactive'
  | 'warning'
  | 'info'

export type StatusAppearance = {
  label: string
  variant: StatusVariant
}

export const BUILD_STATUS: Record<DistributionBuildStatus, StatusAppearance> = {
  [DistributionBuildStatus.Waiting]: { label: 'Waiting', variant: 'pending' },
  [DistributionBuildStatus.Processing]: {
    label: 'Processing',
    variant: 'processing',
  },
  [DistributionBuildStatus.Building]: {
    label: 'Building',
    variant: 'processing',
  },
  [DistributionBuildStatus.Signing]: {
    label: 'Signing',
    variant: 'processing',
  },
  [DistributionBuildStatus.Ready]: { label: 'Ready', variant: 'success' },
  [DistributionBuildStatus.Failed]: { label: 'Failed', variant: 'error' },
  [DistributionBuildStatus.Canceled]: {
    label: 'Canceled',
    variant: 'inactive',
  },
}

export const CONNECTION_STATUS: Record<
  DistributionConnectionStatus,
  StatusAppearance
> = {
  [DistributionConnectionStatus.Active]: {
    label: 'Active',
    variant: 'success',
  },
  [DistributionConnectionStatus.Invalid]: {
    label: 'Invalid',
    variant: 'error',
  },
}

export const SIGNING_IDENTITY_STATUS: Record<
  DistributionSigningIdentityStatus,
  StatusAppearance
> = {
  [DistributionSigningIdentityStatus.Active]: {
    label: 'Active',
    variant: 'success',
  },
  [DistributionSigningIdentityStatus.Expiring]: {
    label: 'Expiring',
    variant: 'warning',
  },
  [DistributionSigningIdentityStatus.Expired]: {
    label: 'Expired',
    variant: 'error',
  },
  [DistributionSigningIdentityStatus.Revoked]: {
    label: 'Revoked',
    variant: 'inactive',
  },
}

export const ARTIFACT_STATUS: Record<
  DistributionArtifactStatus,
  StatusAppearance
> = {
  [DistributionArtifactStatus.Uploading]: {
    label: 'Uploading',
    variant: 'processing',
  },
  [DistributionArtifactStatus.Processing]: {
    label: 'Processing',
    variant: 'processing',
  },
  [DistributionArtifactStatus.Ready]: { label: 'Ready', variant: 'success' },
  [DistributionArtifactStatus.Invalid]: { label: 'Invalid', variant: 'error' },
}

export const SUBMISSION_STATUS: Record<
  DistributionSubmissionStatus,
  StatusAppearance
> = {
  [DistributionSubmissionStatus.Waiting]: {
    label: 'Waiting',
    variant: 'pending',
  },
  [DistributionSubmissionStatus.Validating]: {
    label: 'Validating',
    variant: 'processing',
  },
  [DistributionSubmissionStatus.Uploading]: {
    label: 'Uploading',
    variant: 'processing',
  },
  [DistributionSubmissionStatus.Processing]: {
    label: 'Processing',
    variant: 'processing',
  },
  [DistributionSubmissionStatus.Pending]: {
    label: 'Pending',
    variant: 'warning',
  },
  [DistributionSubmissionStatus.Reviewing]: {
    label: 'In review',
    variant: 'processing',
  },
  [DistributionSubmissionStatus.Approved]: {
    label: 'Approved',
    variant: 'info',
  },
  [DistributionSubmissionStatus.Published]: {
    label: 'Published',
    variant: 'success',
  },
  [DistributionSubmissionStatus.Rejected]: {
    label: 'Rejected',
    variant: 'error',
  },
  [DistributionSubmissionStatus.Halted]: {
    label: 'Halted',
    variant: 'warning',
  },
  [DistributionSubmissionStatus.Failed]: { label: 'Failed', variant: 'error' },
  [DistributionSubmissionStatus.Canceled]: {
    label: 'Canceled',
    variant: 'inactive',
  },
}

export const RELEASE_STATUS: Record<
  DistributionReleaseStatus,
  StatusAppearance
> = {
  [DistributionReleaseStatus.Draft]: { label: 'Draft', variant: 'inactive' },
  [DistributionReleaseStatus.Active]: {
    label: 'Active',
    variant: 'processing',
  },
  [DistributionReleaseStatus.Published]: {
    label: 'Published',
    variant: 'success',
  },
  [DistributionReleaseStatus.Attention]: {
    label: 'Needs attention',
    variant: 'error',
  },
}

export const CHECK_SEVERITY: Record<
  DistributionCheckSeverity,
  StatusAppearance
> = {
  [DistributionCheckSeverity.Error]: { label: 'Blocker', variant: 'error' },
  [DistributionCheckSeverity.Warning]: { label: 'Warning', variant: 'warning' },
}

export function statusAppearance(
  status: string,
  map: Record<string, StatusAppearance>,
): StatusAppearance {
  if (Object.hasOwn(map, status)) return map[status]
  const label = status
    ? status.charAt(0).toUpperCase() + status.slice(1)
    : 'Unknown'
  return { label, variant: 'info' }
}

const ACTIVE_BUILD_STATUSES: readonly string[] = [
  DistributionBuildStatus.Waiting,
  DistributionBuildStatus.Processing,
  DistributionBuildStatus.Building,
  DistributionBuildStatus.Signing,
]

const PENDING_ARTIFACT_STATUSES: readonly string[] = [
  DistributionArtifactStatus.Uploading,
  DistributionArtifactStatus.Processing,
]

const CANCELABLE_SUBMISSION_STATUSES: readonly string[] = [
  DistributionSubmissionStatus.Waiting,
  DistributionSubmissionStatus.Validating,
  DistributionSubmissionStatus.Uploading,
  DistributionSubmissionStatus.Processing,
  DistributionSubmissionStatus.Pending,
  DistributionSubmissionStatus.Reviewing,
  DistributionSubmissionStatus.Approved,
]

const RELEASED_SUBMISSION_STEPS: readonly string[] = ['released', 'settled']

export const ACTIVE_SUBMISSION_STATUSES: readonly string[] = [
  ...CANCELABLE_SUBMISSION_STATUSES,
  DistributionSubmissionStatus.Halted,
]

export function isBuildActive(status: string): boolean {
  return ACTIVE_BUILD_STATUSES.includes(status)
}

export function isArtifactPending(status: string): boolean {
  return PENDING_ARTIFACT_STATUSES.includes(status)
}

function isRollingOut(status: string, rollout: number): boolean {
  return status === DistributionSubmissionStatus.Published && rollout < 1
}

export function isSubmissionActive(status: string, rollout: number): boolean {
  return (
    ACTIVE_SUBMISSION_STATUSES.includes(status) || isRollingOut(status, rollout)
  )
}

export type SubmissionState = {
  status: string
  rollout: number
  automatic: boolean
  provider: string
  step?: string
}

export type SubmissionActions = {
  cancel: boolean
  halt: boolean
  resume: boolean
  publish: boolean
  rollout: boolean
}

export function submissionActions({
  status,
  rollout,
  automatic,
  provider,
  step = '',
}: SubmissionState): SubmissionActions {
  const rollingOut = isRollingOut(status, rollout)
  const halted = status === DistributionSubmissionStatus.Halted
  const releasedOnGoogle =
    provider === DistributionProvider.Google &&
    RELEASED_SUBMISSION_STEPS.includes(step)
  return {
    cancel:
      CANCELABLE_SUBMISSION_STATUSES.includes(status) && !releasedOnGoogle,
    halt: rollingOut,
    resume: halted,
    publish: status === DistributionSubmissionStatus.Approved && !automatic,
    rollout: provider === DistributionProvider.Google && (rollingOut || halted),
  }
}

export function rolloutPercent(rollout: number): number {
  return Math.round(rollout * 100)
}

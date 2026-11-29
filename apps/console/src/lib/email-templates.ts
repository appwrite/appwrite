import { ProjectEmailTemplateId } from '@appwrite.io/console'

export interface EmailTemplateVariable {
  variable: string
  description: string
}

export interface EmailTemplateType {
  type: ProjectEmailTemplateId
  label: string
  description: string
  variables: EmailTemplateVariable[]
}

const USER: EmailTemplateVariable = {
  variable: '{{user}}',
  description: 'User name',
}
const PROJECT: EmailTemplateVariable = {
  variable: '{{project}}',
  description: 'Project name',
}
const REDIRECT: EmailTemplateVariable = {
  variable: '{{redirect}}',
  description: 'Redirect URL',
}
const OTP: EmailTemplateVariable = {
  variable: '{{otp}}',
  description: 'One-time password code',
}
const AGENT: EmailTemplateVariable[] = [
  { variable: '{{agentClient}}', description: 'Client name' },
  { variable: '{{agentDevice}}', description: 'Device name' },
  { variable: '{{agentOs}}', description: 'Operating system name' },
]
const PHRASE: EmailTemplateVariable = {
  variable: '{{phrase}}',
  description: 'Security phrase',
}

/**
 * Every template the server accepts, keyed by its id. The record is exhaustive
 * over `ProjectEmailTemplateId`, which the server derives from
 * `app/config/locale/templates.php`, so a template added there cannot ship
 * without Console copy for it.
 */
const EMAIL_TEMPLATES: Record<
  ProjectEmailTemplateId,
  Omit<EmailTemplateType, 'type'>
> = {
  [ProjectEmailTemplateId.Verification]: {
    label: 'Verification',
    description:
      'Send a verification email to users that sign in with their email and password.',
    variables: [USER, PROJECT, REDIRECT],
  },
  [ProjectEmailTemplateId.MagicSession]: {
    label: 'Magic URL',
    description: 'Send an email to users that sign in with a magic URL.',
    variables: [USER, PROJECT, REDIRECT, ...AGENT],
  },
  [ProjectEmailTemplateId.OtpSession]: {
    label: 'OTP Session',
    description: 'Send an email to users that sign in with an email OTP.',
    variables: [USER, PROJECT, OTP, ...AGENT],
  },
  [ProjectEmailTemplateId.OtpVerification]: {
    label: 'OTP Verification',
    description:
      'Send an email to users that verify their email address with an OTP.',
    variables: [USER, PROJECT, OTP, ...AGENT, PHRASE],
  },
  [ProjectEmailTemplateId.Recovery]: {
    label: 'Reset Password',
    description: 'Send a recovery email to users that forget their password.',
    variables: [USER, PROJECT, REDIRECT],
  },
  [ProjectEmailTemplateId.OtpRecovery]: {
    label: 'OTP Reset Password',
    description:
      'Send an email to users that reset their password with an OTP.',
    variables: [USER, PROJECT, OTP, ...AGENT, PHRASE],
  },
  [ProjectEmailTemplateId.Invitation]: {
    label: 'Invite User',
    description: 'Send an invitation email to become a member of your project.',
    variables: [
      { variable: '{{team}}', description: 'Team name' },
      USER,
      PROJECT,
      REDIRECT,
    ],
  },
  [ProjectEmailTemplateId.MfaChallenge]: {
    label: '2FA Verification',
    description: 'Send a two-factor authentication email to a user.',
    variables: [USER, PROJECT, OTP, ...AGENT],
  },
  [ProjectEmailTemplateId.SessionAlert]: {
    label: 'Session Alert',
    description: 'Send an email to users when a new session is created.',
    variables: [
      USER,
      PROJECT,
      { variable: '{{device}}', description: 'Device name' },
      { variable: '{{ipAddress}}', description: 'IP address' },
      { variable: '{{country}}', description: 'Country name' },
    ],
  },
}

/** The catalog in the order the Console lists it. */
export const EMAIL_TEMPLATE_TYPES: EmailTemplateType[] = Object.entries(
  EMAIL_TEMPLATES,
).map(([type, template]) => ({
  type: type as ProjectEmailTemplateId,
  ...template,
}))

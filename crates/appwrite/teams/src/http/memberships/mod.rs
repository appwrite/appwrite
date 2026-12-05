//! A team's memberships (`Http/Memberships`), and what each shows of its
//! member under the project's membership privacy policy.

pub mod get;
pub mod list;

use std::collections::{HashMap, HashSet};

use utopia_database::datetime::Timestamp;
use utopia_database::{Database, PermissionType, Query};

use appwrite_core::Result;
use appwrite_core::database::documents::{self, Authenticator, Membership, User};
use appwrite_core::database::memberships::PRIVACY;
use appwrite_core::database::{QUERY_MAX_VALUES, filters};
use appwrite_core::platform::Context;
use appwrite_core::response::{MembershipModel, Render};

/// `!empty($membership->getAttribute('userId'))`: a membership left without
/// its user is neither listed nor found.
pub(crate) fn names_user(membership: &Membership) -> bool {
    !membership.user_id.is_empty() && membership.user_id != "0"
}

/// The member fields a membership shows: those the project's policy
/// (`auths.memberships*`) leaves on, all of them to a privileged user or a
/// key, and all of them of the caller's own membership.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Privacy {
    pub user_name: bool,
    pub user_email: bool,
    pub user_phone: bool,
    pub user_id: bool,
    pub mfa: bool,
    pub user_accessed_at: bool,
}

impl Privacy {
    /// What a member sees of their own membership.
    pub const SELF: Privacy = Privacy {
        user_name: true,
        user_email: true,
        user_phone: true,
        user_id: true,
        mfa: true,
        user_accessed_at: true,
    };

    /// What the caller sees of another member's membership.
    pub fn of(context: &Context) -> Self {
        let past = context.is_privileged() || context.is_key();
        let shown = |field: &str| {
            PRIVACY
                .iter()
                .find(|(name, _, _)| *name == field)
                .is_some_and(|(_, setting, default)| context.project.auth_bool(setting, *default))
                || past
        };
        Privacy {
            user_name: shown("userName"),
            user_email: shown("userEmail"),
            user_phone: shown("userPhone"),
            user_id: shown("userId"),
            mfa: shown("mfa"),
            user_accessed_at: shown("userAccessedAt"),
        }
    }

    /// What the caller sees of `membership`: [`Privacy::SELF`] for their own.
    pub fn for_membership(self, context: &Context, membership: &Membership) -> Self {
        let own = context.user.as_ref().is_some_and(|user| membership.user_internal_id == user.sequence.to_string());
        if own { Privacy::SELF } else { self }
    }

    /// Whether any field is shown: PHP reads the member only then.
    pub fn any(self) -> bool {
        self.user_name || self.user_email || self.user_phone || self.user_id || self.mfa || self.user_accessed_at
    }
}

/// What a membership shows of its member: each field the privacy policy
/// hides keeps the model's default.
#[derive(Debug, Default)]
pub(crate) struct Shown {
    user_id: Option<String>,
    name: String,
    email: String,
    phone: String,
    mfa: bool,
    accessed_at: Option<Timestamp>,
}

impl Shown {
    /// The fields `privacy` shows of `member`, the user the membership names
    /// (`None` when it is not found or not read: PHP's empty document, whose
    /// `$id` is empty).
    pub fn of(member: Option<&User>, privacy: Privacy) -> Self {
        let text = |value: Option<&Option<String>>| value.and_then(Option::clone).unwrap_or_default();
        Shown {
            user_id: privacy.user_id.then(|| member.map(|user| user.id.clone()).unwrap_or_default()),
            name: if privacy.user_name { text(member.map(|user| &user.name)) } else { String::new() },
            email: if privacy.user_email { text(member.map(|user| &user.email)) } else { String::new() },
            phone: if privacy.user_phone { text(member.map(|user| &user.phone)) } else { String::new() },
            mfa: privacy.mfa && member.is_some_and(mfa),
            accessed_at: if privacy.user_accessed_at { member.and_then(|user| user.accessed_at) } else { None },
        }
    }

    pub fn model<'a>(&'a self, membership: &'a Membership, team_name: &'a str, render: Render) -> MembershipModel<'a> {
        MembershipModel {
            membership,
            user_id: self.user_id.as_deref(),
            user_name: &self.name,
            user_email: &self.email,
            user_phone: &self.phone,
            team_name,
            mfa: self.mfa,
            user_accessed_at: self.accessed_at,
            render,
        }
    }
}

/// The member's `mfa`, as the membership shows it: on, and with a second
/// factor to enforce (a verified TOTP authenticator, a verified email or a
/// verified phone).
fn mfa(user: &User) -> bool {
    let filled = |value: &Option<String>| value.as_deref().is_some_and(|v| !v.is_empty() && v != "0");
    // `TOTP::getAuthenticatorFromUser()`: the first of the user's
    // authenticators, newest first, that is a TOTP.
    let totp = user.authenticators.iter().find(|authenticator| authenticator.kind.as_deref() == Some("totp"));
    user.mfa == Some(true)
        && (totp.is_some_and(|totp| totp.verified == Some(true))
            || (filled(&user.email) && user.email_verification == Some(true))
            || (filled(&user.phone) && user.phone_verification == Some(true)))
}

/// The users `ids` name that the caller may read, by `$id`: PHP's
/// `getDocument('users', $userId)` for each membership, read together. Of
/// the user's sub-queries only the TOTP authenticator matters here, and only
/// to a user with MFA on: those are found together too.
pub(crate) async fn members(db: &Database, ids: &[&str]) -> Result<HashMap<String, User>> {
    let mut seen = HashSet::new();
    let distinct: Vec<&str> = ids.iter().copied().filter(|id| !id.is_empty() && seen.insert(*id)).collect();
    let skipped = filters::names(filters::USERS_SUBQUERIES);
    let mut members: HashMap<String, User> = HashMap::with_capacity(distinct.len());
    for chunk in distinct.chunks(QUERY_MAX_VALUES as usize) {
        let queries = vec![Query::equal("$id", chunk.to_vec()), Query::limit(chunk.len() as i64)];
        let found = db.skip_filters(Some(skipped.as_slice()), db.find("users", queries, PermissionType::Read)).await?;
        for user in documents::all::<User>(&found) {
            members.insert(user.id.clone(), user);
        }
    }

    let by_sequence: HashMap<String, String> = members
        .values()
        .filter(|user| user.mfa == Some(true))
        .map(|user| (user.sequence.to_string(), user.id.clone()))
        .collect();
    let with_mfa: Vec<&str> = by_sequence.keys().map(String::as_str).collect();
    let authorization = db.authorization();
    for chunk in with_mfa.chunks(QUERY_MAX_VALUES as usize) {
        let queries = vec![
            Query::equal("userInternalId", chunk.to_vec()),
            Query::equal("type", ["totp"]),
            Query::order_desc("$createdAt", None),
            Query::limit(i64::MAX),
        ];
        let found = authorization.skip(db.find("authenticators", queries, PermissionType::Read)).await?;
        for authenticator in documents::all::<Authenticator>(&found) {
            if let Some(user) = by_sequence.get(&authenticator.user_internal_id).and_then(|id| members.get_mut(id)) {
                user.authenticators.push(authenticator);
            }
        }
    }
    Ok(members)
}

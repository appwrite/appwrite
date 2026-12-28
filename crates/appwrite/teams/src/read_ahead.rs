//! The cache loads a team read makes, started while the request is authenticated
//! ([`appwrite_core::platform::Labels::read_ahead`]): the team, and the membership or the
//! definition of the memberships the route reads. The members' users are read ahead once the
//! memberships are found ([`crate::http::memberships::members`]).

use appwrite_core::platform::{BoxFuture, ReadAhead};

/// [`appwrite_core::platform::ReadAheadFn`] of every Teams route.
pub(crate) fn read_ahead<'a>(ahead: &'a ReadAhead<'a>) -> BoxFuture<'a, ()> {
    Box::pin(async move {
        let Some(team_id) = ahead.param("teamId") else { return };
        ahead.db.read_ahead_document("teams", team_id).await;
        match ahead.param("membershipId") {
            Some(membership_id) => ahead.db.read_ahead_document("memberships", membership_id).await,
            // A list reads the definition for its find, then for its count.
            None => {
                ahead.db.read_ahead_collection("memberships").await;
                ahead.db.read_ahead_collection("memberships").await;
            }
        }
    })
}

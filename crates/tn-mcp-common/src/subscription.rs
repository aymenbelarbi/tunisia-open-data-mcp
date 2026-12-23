//! How a server ends a `subscriptions/listen` it has nothing to send on (ADR-0020, #541).
//!
//! The SDK has already acknowledged the request, with an empty filter. Revision 2026-07-28
//! says a server that ends a subscription itself must send `notifications/cancelled` naming
//! the request, and should then answer it. [`announce_end`] sends the notification; the SDK
//! writes the answer when the handler returns. It is the only `notifications/cancelled` these
//! servers send: the revision allows it for nothing else.

use rmcp::model::{
    CancelledNotification, CancelledNotificationParam, NotificationMetaObject, ServerNotification,
};
use rmcp::service::SubscriptionContext;

use crate::instrument::clipped;

/// Why the subscription ends, as the client is told.
pub const NOTHING_TO_SEND: &str = "The server has no notifications to send on this subscription.";

/// How much of a request's id the log quotes: the client chose it.
const ID_CHARS: usize = 64;

/// Tell the client that the server is ending `subscription`, on the subscription's own
/// stream and before its final result.
///
/// The notification carries the subscription's id in `_meta` as well as in `requestId`,
/// because the revision asks that of every message on the stream. A send that fails means
/// the client is gone, so there is nobody to tell and nothing to report.
///
/// Nothing is sent when the client has already cancelled the request (#547): the revision
/// allows no further message for it. The SDK then drops the final result as well.
pub async fn announce_end(subscription: &SubscriptionContext) {
    let request = subscription.request_context();
    if request.ct.is_cancelled() {
        return;
    }
    tracing::debug!(
        request_id = clipped(&request.id.to_string(), ID_CHARS),
        reason = NOTHING_TO_SEND,
        "ending a subscription"
    );
    let mut params =
        CancelledNotificationParam::new(Some(request.id.clone()), Some(NOTHING_TO_SEND.to_owned()));
    let mut meta = NotificationMetaObject::new();
    meta.set_subscription_id(request.id.clone());
    params.meta = Some(meta);
    let sent = request
        .peer
        .send_notification(ServerNotification::CancelledNotification(
            CancelledNotification::new(params),
        ))
        .await;
    if let Err(error) = sent {
        tracing::debug!(%error, "a client left before its subscription was ended");
    }
}

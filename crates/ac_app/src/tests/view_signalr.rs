use super::*;

#[test]
fn every_kind_has_its_view() {
    let kinds = [
        MessageKind::Handshake,
        MessageKind::Invocation,
        MessageKind::StreamItem,
        MessageKind::Completion,
        MessageKind::StreamInvocation,
        MessageKind::CancelInvocation,
        MessageKind::Ping,
        MessageKind::Close,
        MessageKind::Ack,
        MessageKind::Sequence,
    ];
    for kind in kinds {
        assert_eq!(
            format!("{kind:?}"),
            format!("{:?}", SignalRKindView::from(kind))
        );
    }
}

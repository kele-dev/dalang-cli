//! The text this crate shows in the window, in Indonesian. A test binary of its own, with
//! one test: the language is global, so setting it would disturb tests beside it.

use mandor_adapters::Decoder;
use mandor_adapters::codex_app::AppServerDecoder;
use mandor_core::spec::test_spec;
use mandor_core::{AgentEvent, CliId, Lang, TaskKind, set_lang};

#[test]
fn an_approval_reason_is_indonesian_after_the_choice() {
    set_lang(Lang::Id);
    let spec = test_spec(CliId::Codex, TaskKind::Edit);
    let mut d = AppServerDecoder::new(&spec, "p", None, true);
    d.feed(br#"{"id":1,"result":{}}"#);
    d.feed(br#"{"id":3,"result":{"thread":{"id":"t1"}}}"#);
    let events = d.feed(
        br#"{"id":"x","method":"item/fileChange/requestApproval","params":{"grantRoot":"/etc"}}"#,
    );
    assert!(
        events.iter().any(|e| matches!(
            e,
            AgentEvent::ApprovalRequest { reason: Some(r), .. } if r == "menulis di /etc"
        )),
        "{events:?}"
    );
}

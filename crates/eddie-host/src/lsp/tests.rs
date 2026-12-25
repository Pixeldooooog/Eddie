use super::*;
use crate::{
    documents::{codec, disk},
    lifecycle::Grant,
};
use eddie_core::languages::{Capability, Encoding};
use std::{fs, process::Command, time::Duration};
use tempfile::{tempdir, TempDir};

fn workspace() -> (TempDir, Sessions, Ticket, Ticket) {
    let temp = tempdir().unwrap();
    let paths = ["订单", "other"].map(|name| {
        let dir = temp.path().join(name);
        fs::create_dir(&dir).unwrap();
        fs::write(dir.join("test.go"), "package x\n").unwrap();
        dir
    });
    let s = Sessions::new(temp.path().join("data"));
    let ws = s.open("main", 0, paths.into(), false).unwrap();
    (
        temp,
        s,
        ws.roots[0].ticket.clone(),
        ws.roots[1].ticket.clone(),
    )
}
fn trusted(s: &Sessions, t: &Ticket) -> Grant {
    s.trust("main", t, true).unwrap();
    s.grant("main", t, Access::Execute).unwrap()
}
fn fixture(mode: &str) -> Command {
    let mut cmd = Command::new("/usr/bin/python3");
    cmd.env_clear().args([
        "-I",
        "-S",
        "-u",
        "-c",
        include_str!("../../../../tests/contracts/lsp/session.py"),
        mode,
    ]);
    cmd
}
fn document(g: &Grant, text: &str, v: u32) -> Document {
    let path = "test.go";
    let (bytes, disk) = disk::read(g.boundary.file(path).unwrap(), 1024).unwrap();
    Document {
        path: path.into(),
        language: "go".into(),
        document_version: v,
        text: text.into(),
        format: codec::decode(&bytes, None).unwrap().1,
        disk,
        dirty: true,
    }
}
#[test]
fn ls2_trust_required_reuse_within_root_forged_or_expired_leases_denied() {
    let (_t, s, left, right) = workspace();
    let svc = Service::default();
    let browse = s.grant("main", &left, Access::Browse).unwrap();
    assert_eq!(
        svc.start(&browse, "gopls", &[], &mut fixture("delta")),
        Err(Fault::Forbidden)
    );
    let g = trusted(&s, &left);
    let other = trusted(&s, &right);
    let l = svc.start(&g, "gopls", &[], &mut fixture("delta")).unwrap();
    assert_eq!(l.encoding, Encoding::Utf8);
    assert!(l.capabilities.contains(&Capability::TypeDefinition));
    assert_eq!(
        svc.start(&g, "gopls", &[], &mut Command::new("not-invoked"))
            .unwrap(),
        l
    );
    assert_eq!(svc.with(&other, &l, |_| Ok(())), Err(Fault::Stale));
    let mut forged = l.clone();
    forged.id.clear();
    assert_eq!(svc.stop(&g, &forged), Err(Fault::Stale));
    let pid = svc.with(&g, &l, |c| Ok(c.peer.pid())).unwrap();
    svc.stop(&g, &l).unwrap();
    assert_eq!(unsafe { libc::kill(pid as i32, 0) }, -1);
    assert_eq!(svc.with(&g, &l, |_| Ok(())), Err(Fault::Stale));
    assert_eq!(
        svc.start(&g, "gopls", &[], &mut fixture("bad")),
        Err(Fault::Unsupported)
    );
    let next = svc.start(&g, "gopls", &[], &mut fixture("delta")).unwrap();
    assert_ne!(next.generation, l.generation);
    s.trust("main", &left, false).unwrap();
    assert_eq!(svc.with(&g, &next, |_| Ok(())), Err(Fault::Expired));
    svc.release(&left.token).unwrap();
}
#[test]
fn ls4_delta_and_full_round_trip_crlf_emoji_edits_saved_close_and_published_version() {
    let (_t, s, ticket, _) = workspace();
    let g = trusted(&s, &ticket);
    for mode in ["delta", "full"] {
        let svc = Service::default();
        let l = svc.start(&g, "gopls", &[], &mut fixture(mode)).unwrap();
        let texts = [
            "🍑\r\n行\r\ntest\n",
            "🍎\r\n行\r\ntest\n",
            "🍎\n行\r\ntest\n",
            "🍎\r\n改\r\ntest\n",
            "🍎\r\n改\r\n",
            "\n",
            "",
            "\r\n",
            "\r\n🍎",
        ];
        for (i, text) in texts.into_iter().enumerate() {
            let version = i as u32;
            svc.with(&g, &l, |c| {
                c.sync(document(&g, text, version), false)?;
                let actual = c.ask("inspect", json!({}))?;
                assert_eq!(actual["documents"][0]["text"], text);
                let d = c.diagnostics("test.go", version, false)?;
                assert_eq!(d["items"][0]["documentVersion"], version);
                assert_eq!(d["items"][0]["message"], (version + 1).to_string());
                assert_eq!(
                    c.sync(document(&g, "other", version), false),
                    Err(Fault::Stale)
                );
                Ok(())
            })
            .unwrap();
        }
        svc.with(&g, &l, |c| {
            c.sync(document(&g, texts.last().unwrap(), 8), true)?;
            assert_eq!(c.ask("inspect", json!({}))?["saved"], 1);
            assert_eq!(c.diagnostics("test.go", 8, true)?["items"], json!([]));
            assert_eq!(c.close("test.go", 7), Err(Fault::Stale));
            c.close("test.go", 8)?;
            assert_eq!(c.ask("inspect", json!({}))?["documents"], json!([]));
            Ok(())
        })
        .unwrap();
        svc.release(&ticket.token).unwrap();
    }
}
#[test]
fn ls6_busy_backpressure_and_cancelling_an_inflight_request() {
    let (_t, s, ticket, _) = workspace();
    let g = trusted(&s, &ticket);
    let svc = Service::default();
    let l = svc.start(&g, "gopls", &[], &mut fixture("delta")).unwrap();
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::scope(|group| {
        let job = group.spawn(|| {
            svc.with(&g, &l, |c| {
                tx.send(()).unwrap();
                c.ask("pause", json!({}))
            })
        });
        rx.recv_timeout(Duration::from_secs(2)).unwrap();
        assert_eq!(svc.with(&g, &l, |_| Ok(())), Err(Fault::Busy));
        svc.stop(&g, &l).unwrap();
        assert_eq!(job.join().unwrap(), Err(Fault::Cancelled));
    });
}

#[test]
fn ls4_navigation_filters_cross_root_links_commands_and_stale_edits() {
    use Capability::*;
    let (_t, s, ticket, _) = workspace();
    let g = trusted(&s, &ticket);
    let svc = Service::default();
    let l = svc.start(&g, "gopls", &[], &mut fixture("delta")).unwrap();
    svc.with(&g, &l, |c| {
        c.sync(document(&g, "🍎项()", 42), false)?;
        let q = |capability, outgoing| navigation::Query {
            capability,
            path: "test.go".into(),
            version: 42,
            position: eddie_core::documents::Position { line: 0, utf16: 2 },
            outgoing,
        };
        for capability in [Definition, TypeDefinition, References, Implementation] {
            let r = c.navigate(q(capability, false))?;
            assert_eq!(r["locations"][0]["target"]["start"]["utf16"], 2);
            assert_eq!(r["locations"][0]["target"]["end"]["utf16"], 3);
            assert_eq!(r["locations"][0]["version"], 42);
            assert_eq!(r["skipped"], 1);
        }
        assert_eq!(
            c.navigate(q(DocumentSymbol, false))?["locations"][1]["target"]["label"],
            "内"
        );
        assert_eq!(
            c.navigate(q(Hover, false))?["hover"],
            "<b>literal</b>\n\n第二段"
        );
        let r = c.navigate(q(Completion, false))?;
        assert_eq!(r["choices"].as_array().unwrap().len(), 1);
        assert_eq!(r["choices"][0]["text"], "可用");
        for (outgoing, label) in [(true, "to"), (false, "from")] {
            assert_eq!(
                c.navigate(q(CallHierarchy, outgoing))?["locations"][0]["target"]["label"],
                label
            )
        }
        let mut old = q(Definition, false);
        old.version = 41;
        assert_eq!(c.navigate(old), Err(Fault::Stale));
        Ok(())
    })
    .unwrap();
}

//! M16 (T3) A-share typed `reconcile` evidence / derived `verified` and
//! `sync_order` `evidence.recovery_candidates` coverage.
//!
//! Contract basis: a_server M27–M29 wire (`GET /v1/reconcile` additive
//! `evidence` + new diff kinds; `POST /v1/orders/{id}/sync` additive
//! `evidence.recovery_candidates`) and TODO-M16 §0 (109 定稿).
//! Wiremock/fixture only: no network, no real accounts, no credentials.
//!
//! TDD: written red before the implementation (TODO-M16 T3).

#![cfg(feature = "client-a")]

use broker_client::{
    AClient, ClientConfig, DEFAULT_RECONCILE_MAX_SNAPSHOT_AGE_MS, Error, Order,
    OrderStatusSemantic, ReconcileDiff, ReconcileDiffKind, ReconcileEvidence, ReconcileReport,
    RecoveryCandidate, SyncEvidence,
};
use serde_json::{Map, Value, json};
use wiremock::matchers::{method, path, query_param};
use wiremock::{Mock, MockServer, ResponseTemplate};

const DAY: &str = "2026-12-31";
const COID: &str = "DCA-20261231-1";
const CAPTURED_AT_MS: u64 = 1_798_680_977_000;

// ---------------------------------------------------------------------------
// Shared helpers
// ---------------------------------------------------------------------------

fn client(server: &MockServer) -> AClient {
    AClient::new(ClientConfig::new(server.uri()).retry(0))
}

fn live_client(server: &MockServer) -> AClient {
    client(server)
        .with_live_writes(true)
        .with_live_approval("test-approval")
}

async fn mount_reconcile(server: &MockServer, day: &str, response: Value) {
    Mock::given(method("GET"))
        .and(path("/v1/reconcile"))
        .and(query_param("day", day))
        .respond_with(ResponseTemplate::new(200).set_body_json(response))
        .mount(server)
        .await;
}

async fn fetch_reconcile(body: Value) -> broker_client::Result<ReconcileReport> {
    let server = MockServer::start().await;
    mount_reconcile(&server, DAY, body).await;
    let result = client(&server).reconcile(DAY).await;
    let requests = server.received_requests().await.expect("recorded requests");
    assert_eq!(requests.len(), 1, "reconcile must send exactly one GET");
    assert_eq!(requests[0].method.as_str(), "GET");
    assert_eq!(requests[0].url.path(), "/v1/reconcile");
    assert_eq!(requests[0].url.query(), Some(format!("day={DAY}").as_str()));
    result
}

async fn parse_reconcile(label: &str, body: Value) -> ReconcileReport {
    match fetch_reconcile(body).await {
        Ok(report) => report,
        Err(err) => panic!("{label}: expected Ok, got {err:?}"),
    }
}

fn sync_path(id: &str) -> String {
    format!("/v1/orders/{id}/sync")
}

async fn mount_sync(server: &MockServer, id: &str, response: Value) {
    Mock::given(method("POST"))
        .and(path(sync_path(id)))
        .respond_with(ResponseTemplate::new(200).set_body_json(response))
        .mount(server)
        .await;
}

async fn sync_once(body: Value) -> (broker_client::Result<Order>, usize) {
    let server = MockServer::start().await;
    mount_sync(&server, COID, body).await;
    let adapter = live_client(&server);
    let result = adapter.sync_order(COID).await;
    let requests = server.received_requests().await.expect("recorded requests");
    (result, requests.len())
}

async fn parse_sync(label: &str, body: Value) -> Order {
    let (result, requests) = sync_once(body).await;
    assert_eq!(
        requests, 1,
        "{label}: sync_order must send exactly one POST"
    );
    match result {
        Ok(order) => order,
        Err(err) => panic!("{label}: expected Ok, got {err:?}"),
    }
}

fn assert_decode<T>(label: &str, result: broker_client::Result<T>) {
    match result {
        Err(Error::Decode { source, .. }) => {
            assert!(!source.is_empty(), "{label}: decode source must be set");
        }
        Err(other) => panic!("{label}: expected Decode, got other error {other:?}"),
        Ok(_) => panic!("{label}: expected Decode, got Ok"),
    }
}

fn invalid_request<T>(label: &str, result: broker_client::Result<T>) -> String {
    match result {
        Err(Error::InvalidRequest(message)) => message,
        Err(other) => panic!("{label}: expected InvalidRequest, got other error {other:?}"),
        Ok(_) => panic!("{label}: expected InvalidRequest, got Ok"),
    }
}

fn assert_live_gate_message(message: &str, label: &str) {
    let lower = message.to_ascii_lowercase();
    assert!(
        lower.contains("live write gate"),
        "{label}: message must name the live write gate, got {message:?}"
    );
    assert!(
        lower.contains("approval"),
        "{label}: message must name the approval id, got {message:?}"
    );
}

// ---------------------------------------------------------------------------
// Reconcile fixtures
// ---------------------------------------------------------------------------

fn fresh_evidence() -> Value {
    json!({
        "snapshot_captured_at_ms": CAPTURED_AT_MS,
        "snapshot_age_ms": 1200,
        "positions_available": true,
        "orders_available": true,
        "trades_available": true,
        "positions_today_qty_available": true,
        "transactions_day_count": 0,
        "trades_day_count": 0,
        "sources_used": ["transactions", "trades", "positions.today_qty"]
    })
}

fn evidence_with(edit: impl FnOnce(&mut Map<String, Value>)) -> Value {
    let mut evidence = fresh_evidence();
    edit(
        evidence
            .as_object_mut()
            .expect("evidence fixture must be an object"),
    );
    evidence
}

fn ok_report(evidence: Value) -> Value {
    json!({"day": DAY, "ok": true, "diffs": [], "evidence": evidence})
}

fn ok_report_with(edit: impl FnOnce(&mut Map<String, Value>)) -> Value {
    ok_report(evidence_with(edit))
}

fn legacy_ok_report() -> Value {
    json!({"day": DAY, "ok": true, "diffs": []})
}

fn legacy_diff_report() -> Value {
    json!({
        "day": DAY,
        "ok": false,
        "diffs": [
            {"kind": "position_quantity", "symbol": "512690", "local": 100.0, "account": 200.0},
            {"kind": "cash_change", "symbol": "512690", "local": -123.45, "account": -100.0},
            {"kind": "turnover", "symbol": "159707", "local": 250.0, "account": 0.0}
        ]
    })
}

// ---------------------------------------------------------------------------
// T1 — reconcile typed evidence + derived verified (A)
// ---------------------------------------------------------------------------

#[tokio::test]
async fn reconcile_legacy_m18_payload_without_evidence_is_not_verified() {
    let report = parse_reconcile("legacy_ok", legacy_ok_report()).await;
    assert_eq!(report.ok, Some(true));
    assert!(report.diffs.is_some());
    assert!(report.is_ok(), "legacy is_ok() semantics must be unchanged");
    assert!(report.evidence.is_none());
    assert!(!report.verified(), "missing evidence must never verify");
    assert!(!report.is_authoritative_ok());

    let report = parse_reconcile("legacy_diffs", legacy_diff_report()).await;
    assert_eq!(report.ok, Some(false));
    assert!(report.evidence.is_none());
    assert!(!report.is_ok());
    assert!(!report.verified());
    assert!(!report.is_authoritative_ok());
    let diffs: &[ReconcileDiff] = report.diffs();
    assert_eq!(diffs.len(), 3);
    assert_eq!(
        ReconcileDiffKind::parse(&diffs[0].kind),
        Some(ReconcileDiffKind::PositionQuantity)
    );
    assert_eq!(
        ReconcileDiffKind::parse(&diffs[1].kind),
        Some(ReconcileDiffKind::CashChange)
    );
    assert_eq!(
        ReconcileDiffKind::parse(&diffs[2].kind),
        Some(ReconcileDiffKind::Turnover)
    );

    // `verified` is client-derived, never a wire field: a spoofed wire
    // `verified: true` stays in `extra` and cannot flip the verdict.
    let spoofed = json!({
        "day": DAY,
        "ok": true,
        "diffs": [],
        "verified": true,
        "future_report_key": {"a": 1}
    });
    let report = parse_reconcile("spoofed_wire_verified", spoofed).await;
    assert!(report.evidence.is_none());
    assert_eq!(report.extra["verified"], json!(true));
    assert_eq!(report.extra["future_report_key"]["a"], json!(1));
    assert!(report.extra.get("evidence").is_none());
    assert!(report.is_ok());
    assert!(!report.verified());
    assert!(!report.is_authoritative_ok());
}

#[tokio::test]
async fn reconcile_fresh_available_evidence_is_verified_and_authoritative() {
    let report = parse_reconcile("fresh", ok_report(fresh_evidence())).await;
    assert_eq!(report.ok, Some(true));
    assert!(report.diffs().is_empty());
    assert!(report.extra.get("evidence").is_none());
    assert!(report.is_ok());
    assert!(report.verified());
    assert!(report.is_authoritative_ok());
    assert!(report.verified_with_max_snapshot_age_ms(DEFAULT_RECONCILE_MAX_SNAPSHOT_AGE_MS));
    assert!(
        report.is_authoritative_ok_with_max_snapshot_age_ms(DEFAULT_RECONCILE_MAX_SNAPSHOT_AGE_MS)
    );

    let evidence: &ReconcileEvidence = report.evidence.as_ref().expect("typed evidence");
    assert_eq!(evidence.snapshot_captured_at_ms, Some(CAPTURED_AT_MS));
    assert_eq!(evidence.snapshot_age_ms, Some(1200));
    assert_eq!(evidence.positions_available, Some(true));
    assert_eq!(evidence.orders_available, Some(true));
    assert_eq!(evidence.trades_available, Some(true));
    assert_eq!(evidence.positions_today_qty_available, Some(true));
    assert_eq!(evidence.transactions_day_count, Some(0));
    assert_eq!(evidence.trades_day_count, Some(0));
    assert_eq!(
        evidence.sources_used,
        vec!["transactions", "trades", "positions.today_qty"]
    );
    assert!(evidence.extra.get("snapshot_age_ms").is_none());
    assert!(evidence.extra.get("sources_used").is_none());
    assert!(evidence.extra.get("positions_available").is_none());

    // A snapshot age exactly at the default threshold is still fresh.
    let at_limit = parse_reconcile(
        "fresh_at_300_000",
        ok_report_with(|m| {
            m.insert("snapshot_age_ms".into(), json!(300_000));
        }),
    )
    .await;
    assert!(at_limit.verified());
    assert!(at_limit.is_authoritative_ok());
}

#[tokio::test]
async fn reconcile_snapshot_age_default_threshold_boundaries() {
    assert_eq!(DEFAULT_RECONCILE_MAX_SNAPSHOT_AGE_MS, 300_000);

    let cases = [
        ("age_zero", 0_i64, true),
        ("age_one", 1, true),
        ("age_299_999", 299_999, true),
        ("age_300_000", 300_000, true),
        ("age_300_001", 300_001, false),
    ];
    for (label, age, expected) in cases {
        let report = parse_reconcile(
            label,
            ok_report_with(|m| {
                m.insert("snapshot_age_ms".into(), json!(age));
            }),
        )
        .await;
        assert_eq!(
            report.evidence.as_ref().and_then(|e| e.snapshot_age_ms),
            Some(age),
            "{label}: age parsed"
        );
        assert_eq!(report.verified(), expected, "{label}: verified()");
        assert_eq!(
            report.is_authoritative_ok(),
            expected,
            "{label}: is_authoritative_ok()"
        );
        assert!(
            report.is_ok(),
            "{label}: legacy is_ok() stays true (ok=true, diffs=[])"
        );
    }
}

#[tokio::test]
async fn reconcile_snapshot_age_missing_null_or_negative_is_not_verified() {
    let negative = parse_reconcile(
        "age_negative",
        ok_report_with(|m| {
            m.insert("snapshot_age_ms".into(), json!(-1));
        }),
    )
    .await;
    let evidence = negative
        .evidence
        .as_ref()
        .expect("negative age parses; it is not a Decode error");
    assert_eq!(evidence.snapshot_age_ms, Some(-1));
    assert!(negative.is_ok(), "legacy is_ok() unchanged");
    assert!(!negative.verified());
    assert!(!negative.is_authoritative_ok());

    let missing = parse_reconcile(
        "age_missing",
        ok_report_with(|m| {
            m.remove("snapshot_age_ms");
        }),
    )
    .await;
    assert_eq!(
        missing.evidence.as_ref().and_then(|e| e.snapshot_age_ms),
        None
    );
    assert!(!missing.verified());
    assert!(!missing.is_authoritative_ok());

    let null = parse_reconcile(
        "age_null",
        ok_report_with(|m| {
            m.insert("snapshot_age_ms".into(), Value::Null);
        }),
    )
    .await;
    assert_eq!(null.evidence.as_ref().and_then(|e| e.snapshot_age_ms), None);
    assert!(!null.verified());
    assert!(!null.is_authoritative_ok());
}

#[tokio::test]
async fn reconcile_snapshot_captured_at_zero_or_missing_is_not_verified() {
    let zero = parse_reconcile(
        "captured_zero",
        ok_report_with(|m| {
            m.insert("snapshot_captured_at_ms".into(), json!(0));
        }),
    )
    .await;
    assert_eq!(
        zero.evidence
            .as_ref()
            .and_then(|e| e.snapshot_captured_at_ms),
        Some(0)
    );
    assert!(!zero.verified());
    assert!(!zero.is_authoritative_ok());

    let missing = parse_reconcile(
        "captured_missing",
        ok_report_with(|m| {
            m.remove("snapshot_captured_at_ms");
        }),
    )
    .await;
    assert_eq!(
        missing
            .evidence
            .as_ref()
            .and_then(|e| e.snapshot_captured_at_ms),
        None
    );
    assert!(!missing.verified());
    assert!(!missing.is_authoritative_ok());

    let null = parse_reconcile(
        "captured_null",
        ok_report_with(|m| {
            m.insert("snapshot_captured_at_ms".into(), Value::Null);
        }),
    )
    .await;
    assert_eq!(
        null.evidence
            .as_ref()
            .and_then(|e| e.snapshot_captured_at_ms),
        None
    );
    assert!(!null.verified());
    assert!(!null.is_authoritative_ok());

    let one = parse_reconcile(
        "captured_one",
        ok_report_with(|m| {
            m.insert("snapshot_captured_at_ms".into(), json!(1));
        }),
    )
    .await;
    assert!(one.verified());
    assert!(one.is_authoritative_ok());
}

#[tokio::test]
async fn reconcile_each_availability_flag_false_or_missing_is_not_verified() {
    for flag in [
        "positions_available",
        "orders_available",
        "trades_available",
        "positions_today_qty_available",
    ] {
        let false_report = parse_reconcile(
            flag,
            ok_report_with(|m| {
                m.insert(flag.into(), json!(false));
            }),
        )
        .await;
        assert!(
            false_report.evidence.is_some(),
            "{flag}=false: evidence still parses"
        );
        assert!(!false_report.verified(), "{flag}=false must not verify");
        assert!(
            !false_report.is_authoritative_ok(),
            "{flag}=false must not be authoritative"
        );
        assert!(
            false_report.is_ok(),
            "{flag}=false: legacy is_ok() unchanged"
        );

        let missing_report = parse_reconcile(
            flag,
            ok_report_with(|m| {
                m.remove(flag);
            }),
        )
        .await;
        assert!(missing_report.evidence.is_some(), "{flag} missing: parses");
        assert!(!missing_report.verified(), "{flag} missing must not verify");
        assert!(
            !missing_report.is_authoritative_ok(),
            "{flag} missing must not be authoritative"
        );

        let null_report = parse_reconcile(
            flag,
            ok_report_with(|m| {
                m.insert(flag.into(), Value::Null);
            }),
        )
        .await;
        assert!(!null_report.verified(), "{flag}=null must not verify");
        assert!(
            !null_report.is_authoritative_ok(),
            "{flag}=null must not be authoritative"
        );
    }
}

#[tokio::test]
async fn reconcile_evidence_missing_null_or_empty_is_not_verified() {
    let missing = parse_reconcile("legacy_missing_evidence", legacy_ok_report()).await;
    assert!(missing.evidence.is_none());
    assert!(missing.is_ok());
    assert!(!missing.verified());
    assert!(!missing.is_authoritative_ok());

    let null = parse_reconcile(
        "evidence_null",
        json!({"day": DAY, "ok": true, "diffs": [], "evidence": null}),
    )
    .await;
    assert!(null.evidence.is_none());
    assert!(null.is_ok());
    assert!(!null.verified());
    assert!(!null.is_authoritative_ok());

    let empty = parse_reconcile("evidence_empty_object", ok_report(json!({}))).await;
    let evidence: &ReconcileEvidence = empty
        .evidence
        .as_ref()
        .expect("{} is typed evidence with all fields absent");
    assert_eq!(evidence.snapshot_captured_at_ms, None);
    assert_eq!(evidence.snapshot_age_ms, None);
    assert_eq!(evidence.positions_available, None);
    assert_eq!(evidence.orders_available, None);
    assert_eq!(evidence.trades_available, None);
    assert_eq!(evidence.positions_today_qty_available, None);
    assert_eq!(evidence.transactions_day_count, None);
    assert_eq!(evidence.trades_day_count, None);
    assert!(evidence.sources_used.is_empty());
    assert!(empty.is_ok());
    assert!(!empty.verified());
    assert!(!empty.is_authoritative_ok());
}

#[tokio::test]
async fn reconcile_ok_and_diffs_fail_closed_conditions() {
    let cases = [
        (
            "ok_missing",
            json!({"day": DAY, "diffs": [], "evidence": fresh_evidence()}),
            None,
        ),
        (
            "ok_null",
            json!({"day": DAY, "ok": null, "diffs": [], "evidence": fresh_evidence()}),
            None,
        ),
        (
            "ok_false",
            json!({"day": DAY, "ok": false, "diffs": [], "evidence": fresh_evidence()}),
            Some(false),
        ),
    ];
    for (label, body, expected_ok) in cases {
        let report = parse_reconcile(label, body).await;
        assert_eq!(report.ok, expected_ok, "{label}: ok field");
        assert!(!report.is_ok(), "{label}: legacy is_ok()");
        assert!(!report.verified(), "{label}: verified()");
        assert!(!report.is_authoritative_ok(), "{label}: authoritative");
    }

    let non_empty = parse_reconcile(
        "ok_true_diffs_non_empty",
        json!({
            "day": DAY,
            "ok": true,
            "diffs": [
                {"kind": "position_quantity", "symbol": "512690", "local": 0.0, "account": 100.0}
            ],
            "evidence": fresh_evidence()
        }),
    )
    .await;
    assert_eq!(non_empty.diffs().len(), 1);
    assert!(!non_empty.is_ok());
    assert!(!non_empty.verified());
    assert!(!non_empty.is_authoritative_ok());

    let missing_diffs = parse_reconcile(
        "ok_true_diffs_missing",
        json!({"day": DAY, "ok": true, "evidence": fresh_evidence()}),
    )
    .await;
    assert!(missing_diffs.diffs.is_none());
    assert!(!missing_diffs.is_ok());
    assert!(!missing_diffs.verified());
    assert!(!missing_diffs.is_authoritative_ok());

    let null_diffs = parse_reconcile(
        "ok_true_diffs_null",
        json!({"day": DAY, "ok": true, "diffs": null, "evidence": fresh_evidence()}),
    )
    .await;
    assert!(null_diffs.diffs.is_none());
    assert!(!null_diffs.is_ok());
    assert!(!null_diffs.verified());
    assert!(!null_diffs.is_authoritative_ok());
}

#[test]
fn reconcile_diff_kind_known_values_parse_and_as_str_round_trip() {
    let table = [
        ("position_quantity", ReconcileDiffKind::PositionQuantity),
        ("cash_change", ReconcileDiffKind::CashChange),
        ("turnover", ReconcileDiffKind::Turnover),
        (
            "broker_activity_unrecorded",
            ReconcileDiffKind::BrokerActivityUnrecorded,
        ),
        (
            "local_fill_unmatched",
            ReconcileDiffKind::LocalFillUnmatched,
        ),
        (
            "account_coverage_missing",
            ReconcileDiffKind::AccountCoverageMissing,
        ),
        ("snapshot_stale", ReconcileDiffKind::SnapshotStale),
    ];
    for (raw, kind) in table {
        assert_eq!(ReconcileDiffKind::parse(raw), Some(kind), "{raw}: parse");
        assert_eq!(kind.as_str(), raw, "{raw}: as_str");
    }
    for unknown in [
        "",
        "weird_kind",
        "position-quantity",
        "PositionQuantity",
        "POSITION_QUANTITY",
        "broker_activity",
        "local_fill",
        "account_coverage",
        "snapshot-stale",
        "snapshot_stale ",
    ] {
        assert_eq!(
            ReconcileDiffKind::parse(unknown),
            None,
            "{unknown:?}: unknown kind must not parse"
        );
    }
}

#[tokio::test]
async fn reconcile_parses_new_diff_kinds_with_extra() {
    let expected = [
        ("position_quantity", ReconcileDiffKind::PositionQuantity),
        ("cash_change", ReconcileDiffKind::CashChange),
        ("turnover", ReconcileDiffKind::Turnover),
        (
            "broker_activity_unrecorded",
            ReconcileDiffKind::BrokerActivityUnrecorded,
        ),
        (
            "local_fill_unmatched",
            ReconcileDiffKind::LocalFillUnmatched,
        ),
        (
            "account_coverage_missing",
            ReconcileDiffKind::AccountCoverageMissing,
        ),
        ("snapshot_stale", ReconcileDiffKind::SnapshotStale),
    ];
    let diffs: Vec<Value> = expected
        .iter()
        .enumerate()
        .map(|(index, (kind, _))| {
            json!({
                "kind": *kind,
                "symbol": format!("{:06}", 500_000 + index),
                "local": index as f64,
                "account": (index as f64) + 1.0,
                "note": format!("detail-{index}")
            })
        })
        .collect();
    let report = parse_reconcile(
        "all_known_kinds",
        json!({
            "day": DAY,
            "ok": false,
            "diffs": diffs,
            "evidence": fresh_evidence()
        }),
    )
    .await;
    assert!(!report.is_ok());
    assert!(!report.verified());
    assert!(!report.is_authoritative_ok());

    let parsed: &[ReconcileDiff] = report.diffs();
    assert_eq!(parsed.len(), expected.len());
    for (index, (kind, variant)) in expected.iter().enumerate() {
        assert_eq!(parsed[index].kind, *kind, "diff[{index}]: kind preserved");
        assert_eq!(
            ReconcileDiffKind::parse(&parsed[index].kind),
            Some(*variant),
            "diff[{index}]: typed kind"
        );
        assert_eq!(
            parsed[index].symbol,
            format!("{:06}", 500_000 + index),
            "diff[{index}]: symbol"
        );
        assert_eq!(parsed[index].local, index as f64, "diff[{index}]: local");
        assert_eq!(
            parsed[index].account,
            (index as f64) + 1.0,
            "diff[{index}]: account"
        );
        assert_eq!(
            parsed[index].extra["note"],
            json!(format!("detail-{index}")),
            "diff[{index}]: unknown key preserved in extra"
        );
        assert!(
            parsed[index].extra.get("kind").is_none(),
            "diff[{index}]: kind stays typed"
        );
    }
}

#[tokio::test]
async fn reconcile_unknown_diff_kind_is_preserved_and_not_verified() {
    let report = parse_reconcile(
        "unknown_kind_ok_true",
        json!({
            "day": DAY,
            "ok": true,
            "diffs": [{
                "kind": "weird_kind",
                "symbol": "512690",
                "local": 0.0,
                "account": 100.0,
                "mystery": {"n": 7},
                "note": "future diff kind"
            }],
            "evidence": fresh_evidence()
        }),
    )
    .await;
    assert_eq!(report.ok, Some(true));
    assert!(!report.is_ok(), "non-empty diffs keep legacy is_ok() false");
    assert!(
        !report.verified(),
        "unknown diff kinds are never silently dropped"
    );
    assert!(!report.is_authoritative_ok());

    let diffs: &[ReconcileDiff] = report.diffs();
    assert_eq!(diffs.len(), 1);
    assert_eq!(diffs[0].kind, "weird_kind");
    assert_eq!(ReconcileDiffKind::parse(&diffs[0].kind), None);
    assert_eq!(diffs[0].symbol, "512690");
    assert_eq!(diffs[0].local, 0.0);
    assert_eq!(diffs[0].account, 100.0);
    assert_eq!(diffs[0].extra["mystery"]["n"], json!(7));
    assert_eq!(diffs[0].extra["note"], json!("future diff kind"));
    assert!(diffs[0].extra.get("kind").is_none());
    assert!(diffs[0].extra.get("symbol").is_none());
}

#[tokio::test]
async fn reconcile_unknown_sources_used_are_preserved_and_do_not_invalidate() {
    let report = parse_reconcile(
        "unknown_source",
        ok_report(evidence_with(|m| {
            m.insert(
                "sources_used".into(),
                json!(["transactions", "future_source", "positions.today_qty"]),
            );
        })),
    )
    .await;
    assert!(
        report.verified(),
        "unknown sources_used values must not flip verified to false"
    );
    assert!(report.is_authoritative_ok());
    let evidence: &ReconcileEvidence = report.evidence.as_ref().expect("evidence");
    assert_eq!(
        evidence.sources_used,
        vec!["transactions", "future_source", "positions.today_qty"]
    );
    assert!(evidence.extra.get("sources_used").is_none());

    let missing = parse_reconcile(
        "sources_used_missing",
        ok_report(evidence_with(|m| {
            m.remove("sources_used");
        })),
    )
    .await;
    assert!(missing.verified());
    let evidence: &ReconcileEvidence = missing.evidence.as_ref().expect("evidence");
    assert!(evidence.sources_used.is_empty());
}

#[tokio::test]
async fn reconcile_evidence_extra_unknown_keys_are_preserved_and_verified() {
    let report = parse_reconcile(
        "evidence_extra",
        ok_report(evidence_with(|m| {
            m.insert("future_field".into(), json!({"nested": [1, 2, 3]}));
            m.insert("custom_count".into(), json!(5));
            m.insert("sources_used".into(), json!(["trades", "future_source"]));
        })),
    )
    .await;
    assert!(report.verified());
    assert!(report.is_authoritative_ok());
    let evidence: &ReconcileEvidence = report.evidence.as_ref().expect("evidence");
    assert_eq!(evidence.extra["future_field"]["nested"][1], json!(2));
    assert_eq!(evidence.extra["custom_count"], json!(5));
    for known in [
        "snapshot_captured_at_ms",
        "snapshot_age_ms",
        "positions_available",
        "orders_available",
        "trades_available",
        "transactions_day_count",
        "trades_day_count",
        "positions_today_qty_available",
        "sources_used",
    ] {
        assert!(
            evidence.extra.get(known).is_none(),
            "{known} must not be duplicated in evidence.extra"
        );
    }
    assert!(report.extra.get("evidence").is_none());
}

#[tokio::test]
async fn reconcile_evidence_typed_fields_and_round_trip() {
    let report = parse_reconcile(
        "typed_fields",
        json!({
            "day": DAY,
            "ok": true,
            "diffs": [],
            "evidence": evidence_with(|m| {
                m.insert("transactions_day_count".into(), json!(3));
                m.insert("trades_day_count".into(), json!(5));
                m.insert("future_key".into(), json!("kept"));
            }),
            "future_report_key": {"a": 1}
        }),
    )
    .await;
    assert!(report.verified());
    assert_eq!(report.extra["future_report_key"]["a"], json!(1));
    assert!(report.extra.get("evidence").is_none());

    let evidence: &ReconcileEvidence = report.evidence.as_ref().expect("evidence");
    assert_eq!(evidence.snapshot_captured_at_ms, Some(CAPTURED_AT_MS));
    assert_eq!(evidence.snapshot_age_ms, Some(1200));
    assert_eq!(evidence.positions_available, Some(true));
    assert_eq!(evidence.orders_available, Some(true));
    assert_eq!(evidence.trades_available, Some(true));
    assert_eq!(evidence.positions_today_qty_available, Some(true));
    assert_eq!(evidence.transactions_day_count, Some(3));
    assert_eq!(evidence.trades_day_count, Some(5));
    assert_eq!(
        evidence.sources_used,
        vec!["transactions", "trades", "positions.today_qty"]
    );
    assert_eq!(evidence.extra["future_key"], json!("kept"));
    assert!(evidence.extra.get("future_report_key").is_none());

    let serialized = serde_json::to_value(evidence).expect("ReconcileEvidence must serialize");
    assert_eq!(serialized["snapshot_captured_at_ms"], json!(CAPTURED_AT_MS));
    assert_eq!(serialized["snapshot_age_ms"], json!(1200));
    assert_eq!(serialized["positions_available"], json!(true));
    assert_eq!(serialized["positions_today_qty_available"], json!(true));
    assert_eq!(serialized["transactions_day_count"], json!(3));
    assert_eq!(serialized["trades_day_count"], json!(5));
    assert_eq!(
        serialized["sources_used"],
        json!(["transactions", "trades", "positions.today_qty"])
    );
    assert_eq!(
        serialized["future_key"],
        json!("kept"),
        "unknown evidence keys flatten at the top level"
    );
    assert!(serialized.get("extra").is_none());
    let round_tripped: ReconcileEvidence =
        serde_json::from_value(serialized).expect("ReconcileEvidence must deserialize back");
    assert_eq!(&round_tripped, evidence);
}

#[tokio::test]
async fn reconcile_verified_with_custom_max_snapshot_age_ms_boundaries() {
    let at_1000 = parse_reconcile(
        "age_1000",
        ok_report_with(|m| {
            m.insert("snapshot_age_ms".into(), json!(1000));
        }),
    )
    .await;
    assert!(at_1000.verified());
    assert!(at_1000.verified_with_max_snapshot_age_ms(1000));
    assert!(at_1000.is_authoritative_ok_with_max_snapshot_age_ms(1000));

    let at_1001 = parse_reconcile(
        "age_1001",
        ok_report_with(|m| {
            m.insert("snapshot_age_ms".into(), json!(1001));
        }),
    )
    .await;
    assert!(at_1001.verified(), "default 300_000 threshold still passes");
    assert!(at_1001.is_authoritative_ok());
    assert!(!at_1001.verified_with_max_snapshot_age_ms(1000));
    assert!(!at_1001.is_authoritative_ok_with_max_snapshot_age_ms(1000));

    let at_default_limit = parse_reconcile(
        "age_300_000_custom",
        ok_report_with(|m| {
            m.insert("snapshot_age_ms".into(), json!(300_000));
        }),
    )
    .await;
    assert!(at_default_limit.verified());
    assert!(at_default_limit.is_authoritative_ok());
    assert!(!at_default_limit.verified_with_max_snapshot_age_ms(1000));
    assert!(!at_default_limit.is_authoritative_ok_with_max_snapshot_age_ms(1000));

    let zero_limit = parse_reconcile(
        "age_zero_max_zero",
        ok_report_with(|m| {
            m.insert("snapshot_age_ms".into(), json!(0));
        }),
    )
    .await;
    assert!(zero_limit.verified_with_max_snapshot_age_ms(0));

    // A custom threshold never overrides ok/diffs/evidence fail-closed rules.
    let not_ok = parse_reconcile(
        "custom_max_ok_false",
        json!({"day": DAY, "ok": false, "diffs": [], "evidence": fresh_evidence()}),
    )
    .await;
    assert!(!not_ok.verified_with_max_snapshot_age_ms(300_000));
    assert!(!not_ok.is_authoritative_ok_with_max_snapshot_age_ms(300_000));

    let no_evidence = parse_reconcile("custom_max_no_evidence", legacy_ok_report()).await;
    assert!(!no_evidence.verified_with_max_snapshot_age_ms(300_000));
    assert!(!no_evidence.is_authoritative_ok_with_max_snapshot_age_ms(300_000));
}

#[tokio::test]
async fn reconcile_evidence_type_mismatches_are_decode() {
    let cases: Vec<(&str, Value)> = vec![
        (
            "age_string",
            ok_report_with(|m| {
                m.insert("snapshot_age_ms".into(), json!("1200"));
            }),
        ),
        (
            "age_float",
            ok_report_with(|m| {
                m.insert("snapshot_age_ms".into(), json!(1200.5));
            }),
        ),
        (
            "captured_string",
            ok_report_with(|m| {
                m.insert("snapshot_captured_at_ms".into(), json!("1798680977000"));
            }),
        ),
        (
            "captured_negative",
            ok_report_with(|m| {
                m.insert("snapshot_captured_at_ms".into(), json!(-1));
            }),
        ),
        (
            "positions_available_string",
            ok_report_with(|m| {
                m.insert("positions_available".into(), json!("true"));
            }),
        ),
        (
            "positions_available_number",
            ok_report_with(|m| {
                m.insert("positions_available".into(), json!(1));
            }),
        ),
        (
            "orders_available_string",
            ok_report_with(|m| {
                m.insert("orders_available".into(), json!("true"));
            }),
        ),
        (
            "trades_available_number",
            ok_report_with(|m| {
                m.insert("trades_available".into(), json!(0));
            }),
        ),
        (
            "today_qty_available_string",
            ok_report_with(|m| {
                m.insert("positions_today_qty_available".into(), json!("yes"));
            }),
        ),
        (
            "transactions_count_string",
            ok_report_with(|m| {
                m.insert("transactions_day_count".into(), json!("0"));
            }),
        ),
        (
            "transactions_count_negative",
            ok_report_with(|m| {
                m.insert("transactions_day_count".into(), json!(-1));
            }),
        ),
        (
            "trades_count_string",
            ok_report_with(|m| {
                m.insert("trades_day_count".into(), json!("5"));
            }),
        ),
        (
            "sources_used_string",
            ok_report_with(|m| {
                m.insert("sources_used".into(), json!("positions.today_qty"));
            }),
        ),
        (
            "sources_used_element_number",
            ok_report_with(|m| {
                m.insert("sources_used".into(), json!([1]));
            }),
        ),
        (
            "evidence_string",
            json!({"day": DAY, "ok": true, "diffs": [], "evidence": "oops"}),
        ),
        (
            "evidence_array",
            json!({"day": DAY, "ok": true, "diffs": [], "evidence": []}),
        ),
        (
            "evidence_number",
            json!({"day": DAY, "ok": true, "diffs": [], "evidence": 1}),
        ),
        (
            "evidence_bool",
            json!({"day": DAY, "ok": true, "diffs": [], "evidence": true}),
        ),
    ];
    for (label, body) in cases {
        assert_decode(label, fetch_reconcile(body).await);
    }

    // Sanity: the unmodified fresh evidence parses and verifies.
    let ok = parse_reconcile("fresh_baseline", ok_report(fresh_evidence())).await;
    assert!(ok.verified());
}

#[tokio::test]
async fn reconcile_replay_unrecorded_broker_activity_is_not_verified() {
    let report = parse_reconcile(
        "replay_512690_159707",
        json!({
            "day": DAY,
            "ok": false,
            "diffs": [
                {"kind": "broker_activity_unrecorded", "symbol": "512690", "local": 0.0, "account": 100.0},
                {"kind": "broker_activity_unrecorded", "symbol": "159707", "local": 0.0, "account": 100.0}
            ],
            "evidence": fresh_evidence()
        }),
    )
    .await;
    assert!(!report.is_ok(), "ok=false must keep legacy is_ok()==false");
    assert!(
        !report.verified(),
        "unrecorded broker activity is not verified even with fresh evidence"
    );
    assert!(!report.is_authoritative_ok());

    let diffs: &[ReconcileDiff] = report.diffs();
    assert_eq!(diffs.len(), 2);
    assert_eq!(diffs[0].symbol, "512690");
    assert_eq!(diffs[0].kind, "broker_activity_unrecorded");
    assert_eq!(
        ReconcileDiffKind::parse(&diffs[0].kind),
        Some(ReconcileDiffKind::BrokerActivityUnrecorded)
    );
    assert_eq!(diffs[0].local, 0.0);
    assert_eq!(diffs[0].account, 100.0);
    assert_eq!(diffs[1].symbol, "159707");
    assert_eq!(diffs[1].kind, "broker_activity_unrecorded");
    assert_eq!(
        ReconcileDiffKind::parse(&diffs[1].kind),
        Some(ReconcileDiffKind::BrokerActivityUnrecorded)
    );
    assert_eq!(diffs[1].local, 0.0);
    assert_eq!(diffs[1].account, 100.0);
}

// ---------------------------------------------------------------------------
// T2 — sync_order evidence / recovery_candidates (B)
// ---------------------------------------------------------------------------

fn working_receipt(coid: &str) -> Value {
    json!({
        "client_order_id": coid,
        "contract_id": "586406",
        "status": "Filled",
        "status_semantic": "working",
        "is_final": false,
        "symbol": "512690",
        "mock": false,
        "filled_quantity": 0.0,
        "fill_price": null,
        "message": "working"
    })
}

fn nmr_receipt(coid: &str) -> Value {
    json!({
        "client_order_id": coid,
        "contract_id": "586406",
        "status": "NeedManualReview",
        "status_semantic": "need_manual_review",
        "is_final": false,
        "symbol": "512690",
        "mock": false,
        "filled_quantity": null,
        "fill_price": null,
        "message": "need manual review"
    })
}

fn with_evidence(mut receipt: Value, evidence: Value) -> Value {
    receipt["evidence"] = evidence;
    receipt
}

fn candidate_with(edit: impl FnOnce(&mut Map<String, Value>)) -> Value {
    let mut value = json!({
        "contract_id": "123456",
        "price": 0.426,
        "quantity": 100.0,
        "trade_id": "T001",
        "trade_date": "2026-12-31",
        "trade_time": "09:31:05"
    });
    edit(
        value
            .as_object_mut()
            .expect("candidate fixture must be an object"),
    );
    value
}

fn sample_candidate() -> Value {
    candidate_with(|_| {})
}

fn malformed_evidence_cases() -> Vec<(&'static str, Value)> {
    vec![
        ("evidence_string", json!("oops")),
        ("evidence_number", json!(42)),
        ("evidence_bool", json!(true)),
        ("evidence_array", json!([sample_candidate()])),
        (
            "candidates_object",
            json!({"recovery_candidates": {"contract_id": "123456"}}),
        ),
        ("candidates_string", json!({"recovery_candidates": "none"})),
        ("candidates_number", json!({"recovery_candidates": 1})),
        ("candidates_null", json!({"recovery_candidates": null})),
        (
            "candidate_not_object",
            json!({"recovery_candidates": ["candidate"]}),
        ),
        ("candidate_null", json!({"recovery_candidates": [null]})),
        (
            "candidate_missing_contract_id",
            json!({"recovery_candidates": [candidate_with(|m| {
                m.remove("contract_id");
            })]}),
        ),
        (
            "candidate_contract_id_null",
            json!({"recovery_candidates": [candidate_with(|m| {
                m.insert("contract_id".into(), Value::Null);
            })]}),
        ),
        (
            "candidate_contract_id_number",
            json!({"recovery_candidates": [candidate_with(|m| {
                m.insert("contract_id".into(), json!(123456));
            })]}),
        ),
        (
            "candidate_missing_trade_id",
            json!({"recovery_candidates": [candidate_with(|m| {
                m.remove("trade_id");
            })]}),
        ),
        (
            "candidate_trade_id_number",
            json!({"recovery_candidates": [candidate_with(|m| {
                m.insert("trade_id".into(), json!(1));
            })]}),
        ),
        (
            "candidate_missing_trade_date",
            json!({"recovery_candidates": [candidate_with(|m| {
                m.remove("trade_date");
            })]}),
        ),
        (
            "candidate_trade_date_number",
            json!({"recovery_candidates": [candidate_with(|m| {
                m.insert("trade_date".into(), json!(20261231));
            })]}),
        ),
        (
            "candidate_missing_trade_time",
            json!({"recovery_candidates": [candidate_with(|m| {
                m.remove("trade_time");
            })]}),
        ),
        (
            "candidate_trade_time_number",
            json!({"recovery_candidates": [candidate_with(|m| {
                m.insert("trade_time".into(), json!(93_105));
            })]}),
        ),
        (
            "candidate_price_string",
            json!({"recovery_candidates": [candidate_with(|m| {
                m.insert("price".into(), json!("0.426"));
            })]}),
        ),
        (
            "candidate_quantity_string",
            json!({"recovery_candidates": [candidate_with(|m| {
                m.insert("quantity".into(), json!("100"));
            })]}),
        ),
        (
            "candidate_price_bool",
            json!({"recovery_candidates": [candidate_with(|m| {
                m.insert("price".into(), json!(true));
            })]}),
        ),
    ]
}

#[tokio::test]
async fn sync_legacy_payload_without_evidence_returns_none_and_empty_candidates() {
    let order = parse_sync("legacy_working", working_receipt(COID)).await;
    assert_eq!(order.client_order_id.as_deref(), Some(COID));
    assert_eq!(
        order.status_semantic_kind(),
        Some(OrderStatusSemantic::Working)
    );
    assert!(
        order.extra.get("evidence").is_none(),
        "legacy payload has no evidence key"
    );
    let evidence: Option<SyncEvidence> = order.sync_evidence().expect("no evidence is Ok(None)");
    assert!(evidence.is_none());
    let candidates: Vec<RecoveryCandidate> = order
        .recovery_candidates()
        .expect("no evidence is Ok(empty)");
    assert!(candidates.is_empty());

    let order = parse_sync("legacy_nmr_without_evidence", nmr_receipt(COID)).await;
    assert_eq!(order.status.as_deref(), Some("NeedManualReview"));
    assert_eq!(
        order.status_semantic_kind(),
        Some(OrderStatusSemantic::NeedManualReview)
    );
    assert_eq!(order.is_final, Some(false));
    assert!(order.extra.get("evidence").is_none());
    let evidence: Option<SyncEvidence> = order
        .sync_evidence()
        .expect("missing evidence key is Ok(None)");
    assert!(evidence.is_none());
    assert!(
        order
            .recovery_candidates()
            .expect("missing evidence key")
            .is_empty()
    );
}

#[tokio::test]
async fn sync_nmr_receipt_with_recovery_candidate_is_typed_and_preserves_fields() {
    for (label, dry_run) in [("dry_run_missing", None), ("dry_run_false", Some(false))] {
        let mut receipt = nmr_receipt(COID);
        if let Some(value) = dry_run {
            receipt["dry_run"] = json!(value);
        }
        let body = with_evidence(
            receipt,
            json!({
                "recovery_candidates": [candidate_with(|m| {
                    m.insert("future_candidate_key".into(), json!("kept"));
                    m.insert("candidate_note".into(), json!("extra"));
                })],
                "future_evidence_key": {"n": 1}
            }),
        );
        let order = parse_sync(label, body).await;
        assert_eq!(
            order.status.as_deref(),
            Some("NeedManualReview"),
            "{label}: status untouched"
        );
        assert_eq!(
            order.status_semantic_kind(),
            Some(OrderStatusSemantic::NeedManualReview),
            "{label}: status_semantic stays in extra"
        );
        assert_eq!(order.is_final, Some(false), "{label}");
        assert_eq!(order.mock, Some(false), "{label}");
        assert_eq!(order.symbol.as_deref(), Some("512690"), "{label}");
        assert_eq!(order.dry_run, dry_run, "{label}");
        assert!(order.fills().is_empty(), "{label}: fills omitted -> empty");
        assert_eq!(order.filled_quantity, None, "{label}");
        assert_eq!(order.fill_price, None, "{label}");
        assert_eq!(
            order.extra["evidence"]["recovery_candidates"]
                .as_array()
                .map(Vec::len),
            Some(1),
            "{label}: evidence stays in Order.extra"
        );

        let evidence: Option<SyncEvidence> = order.sync_evidence().expect("valid evidence");
        let evidence = evidence.unwrap_or_else(|| panic!("{label}: expected Some(SyncEvidence)"));
        let candidates: Vec<RecoveryCandidate> =
            order.recovery_candidates().expect("valid candidates");
        assert_eq!(evidence.recovery_candidates.len(), 1, "{label}");
        assert_eq!(candidates.len(), 1, "{label}");

        for (index, candidate) in [&evidence.recovery_candidates[0], &candidates[0]]
            .into_iter()
            .enumerate()
        {
            assert_eq!(candidate.contract_id, "123456", "{label}[{index}]");
            assert_eq!(candidate.price, Some(0.426), "{label}[{index}]");
            assert_eq!(candidate.quantity, Some(100.0), "{label}[{index}]");
            assert_eq!(candidate.trade_id, "T001", "{label}[{index}]");
            assert_eq!(candidate.trade_date, "2026-12-31", "{label}[{index}]");
            assert_eq!(candidate.trade_time, "09:31:05", "{label}[{index}]");
            assert_eq!(
                candidate.extra["future_candidate_key"],
                json!("kept"),
                "{label}[{index}]: unknown candidate key in extra"
            );
            assert_eq!(
                candidate.extra["candidate_note"],
                json!("extra"),
                "{label}[{index}]"
            );
            for known in [
                "contract_id",
                "price",
                "quantity",
                "trade_id",
                "trade_date",
                "trade_time",
            ] {
                assert!(
                    candidate.extra.get(known).is_none(),
                    "{label}[{index}]: {known} must not be duplicated in candidate.extra"
                );
            }
        }
        assert_eq!(evidence.extra["future_evidence_key"]["n"], json!(1));
        assert!(evidence.extra.get("recovery_candidates").is_none());
        assert!(evidence.extra.get("contract_id").is_none());
    }
}

#[tokio::test]
async fn sync_evidence_empty_candidates_object_and_null_are_supported() {
    let cases: [(&str, Value, bool); 4] = [
        (
            "recovery_candidates_empty",
            json!({"recovery_candidates": []}),
            false,
        ),
        ("evidence_empty_object", json!({}), false),
        (
            "evidence_unknown_key_only",
            json!({"future_evidence_key": 1}),
            false,
        ),
        ("evidence_null", Value::Null, true),
    ];
    for (label, evidence, expect_none) in cases {
        let body = with_evidence(nmr_receipt(COID), evidence);
        let order = parse_sync(label, body).await;
        if expect_none {
            assert_eq!(
                order.extra.get("evidence"),
                Some(&Value::Null),
                "{label}: evidence: null stays in extra"
            );
        }
        let parsed: Option<SyncEvidence> = order.sync_evidence().expect("valid evidence");
        if expect_none {
            assert!(
                parsed.is_none(),
                "{label}: null evidence must map to Ok(None)"
            );
        } else {
            let parsed = parsed.unwrap_or_else(|| panic!("{label}: expected Some(SyncEvidence)"));
            assert!(
                parsed.recovery_candidates.is_empty(),
                "{label}: no candidates"
            );
        }
        let candidates = order.recovery_candidates().expect("valid candidates");
        assert!(
            candidates.is_empty(),
            "{label}: recovery_candidates() is empty"
        );
    }

    let order = parse_sync(
        "evidence_unknown_key_only_extra",
        with_evidence(nmr_receipt(COID), json!({"future_evidence_key": {"n": 1}})),
    )
    .await;
    let parsed = order
        .sync_evidence()
        .expect("valid evidence")
        .expect("Some(SyncEvidence)");
    assert!(parsed.recovery_candidates.is_empty());
    assert_eq!(parsed.extra["future_evidence_key"]["n"], json!(1));
}

#[tokio::test]
async fn sync_candidate_optional_price_and_quantity_default_to_none() {
    let body = with_evidence(
        nmr_receipt(COID),
        json!({
            "recovery_candidates": [{
                "contract_id": "123456",
                "quantity": null,
                "trade_id": "T002",
                "trade_date": "2026-12-31",
                "trade_time": "09:32:00"
            }]
        }),
    );
    let order = parse_sync("optional_price_quantity", body).await;
    let candidates: Vec<RecoveryCandidate> = order.recovery_candidates().expect("valid candidates");
    assert_eq!(candidates.len(), 1);
    assert_eq!(candidates[0].contract_id, "123456");
    assert_eq!(candidates[0].price, None);
    assert_eq!(candidates[0].quantity, None);
    assert_eq!(candidates[0].trade_id, "T002");
    assert_eq!(candidates[0].trade_date, "2026-12-31");
    assert_eq!(candidates[0].trade_time, "09:32:00");
}

#[tokio::test]
async fn sync_malformed_evidence_fails_closed_with_decode_and_one_http() {
    for (label, evidence) in malformed_evidence_cases() {
        let body = with_evidence(nmr_receipt(COID), evidence);
        let (result, requests) = sync_once(body.clone()).await;
        assert_eq!(
            requests, 1,
            "{label}: malformed evidence must fail without a retry"
        );
        assert_decode(label, result);

        let order: Order = match serde_json::from_value(body) {
            Ok(order) => order,
            Err(err) => panic!("{label}: Order must still deserialize leniently: {err}"),
        };
        let evidence_label = format!("{label}: Order::sync_evidence");
        assert_decode(&evidence_label, order.sync_evidence());
        let candidates_label = format!("{label}: Order::recovery_candidates");
        assert_decode(&candidates_label, order.recovery_candidates());
    }
}

#[tokio::test]
async fn sync_gate_still_requires_live_writes_and_approval_with_evidence() {
    let body = with_evidence(
        nmr_receipt(COID),
        json!({"recovery_candidates": [sample_candidate()]}),
    );
    let server = MockServer::start().await;
    mount_sync(&server, COID, body).await;

    let closed = client(&server);
    let message = invalid_request("closed_gate", closed.sync_order(COID).await);
    assert_live_gate_message(&message, "closed_gate");

    let no_approval = client(&server).with_live_writes(true);
    let message = invalid_request("no_approval", no_approval.sync_order(COID).await);
    assert_live_gate_message(&message, "no_approval");

    let blank_approval = client(&server)
        .with_live_writes(true)
        .with_live_approval("   ");
    let message = invalid_request("blank_approval", blank_approval.sync_order(COID).await);
    assert_live_gate_message(&message, "blank_approval");

    let mock_only = live_client(&server).with_mock_only(true);
    let message = invalid_request("mock_only", mock_only.sync_order(COID).await);
    assert!(
        message.contains("mock-only"),
        "mock_only: expected mock-only rejection, got {message:?}"
    );

    assert!(
        server
            .received_requests()
            .await
            .expect("recorded requests")
            .is_empty(),
        "gate rejections must send zero HTTP"
    );

    let adapter = live_client(&server);
    let order = adapter
        .sync_order(COID)
        .await
        .expect("open gate + approval must send the request");
    assert_eq!(order.client_order_id.as_deref(), Some(COID));
    let requests = server.received_requests().await.expect("recorded requests");
    assert_eq!(requests.len(), 1, "open gate sends exactly one POST");
    assert_eq!(requests[0].method.as_str(), "POST");
    assert_eq!(requests[0].url.path(), sync_path(COID));

    // Gate ordering: a closed gate with malformed evidence still rejects with
    // InvalidRequest and zero HTTP (the receipt is never fetched).
    let server = MockServer::start().await;
    mount_sync(
        &server,
        COID,
        with_evidence(nmr_receipt(COID), json!("oops")),
    )
    .await;
    let message = invalid_request(
        "closed_gate_malformed",
        client(&server).sync_order(COID).await,
    );
    assert_live_gate_message(&message, "closed_gate_malformed");
    assert!(
        server
            .received_requests()
            .await
            .expect("recorded requests")
            .is_empty()
    );
}

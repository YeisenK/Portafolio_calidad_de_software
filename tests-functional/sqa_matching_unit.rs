//! SQA, Dimensión 2: pruebas unitarias de caja blanca sobre `src/matching/`.
//!
//! Cada test lleva el ID del camino/caso (ver `tests-functional/CASOS.md`).
//! Para ejecutarlo: `./run_functional.sh` (copia este archivo a `tests/`
//! porque Cargo solo descubre integration tests ahí; usa `tests/common`).

mod common;

use chrono::{TimeZone, Utc};
use matching_service::config;
use matching_service::dimensions::modalities::ELO_MODALITY_ORDER;
use matching_service::matching::candidates::{
    connectivity_admits, cold_start_candidates, elo_window, shared_modality_indices,
};
use matching_service::matching::matrix::{SCHEMA_VERSION, UserMatrix, detect_drift};
use matching_service::matching::pipeline::{
    MatchOptions, apply_nu_elo_per_modality, compose_general_score, match_against_matrix,
};
use matching_service::matching::result::MatchResults;
use matching_service::shared::repositories::student_repository;
use matching_service::shared::structures::interaction::{ActionKind, RawEvent};
use matching_service::shared::structures::student::{ConnectivityState, Gender};
use std::collections::BTreeSet;

fn ev(actor: u32, target: u32, modality: &str, action: ActionKind, sec: i64) -> RawEvent {
    RawEvent {
        actor_id: actor,
        target_id: target,
        modality: modality.to_string(),
        action,
        ts: Utc.timestamp_opt(1_700_000_000 + sec, 0).unwrap(),
    }
}

// ───────────────────────── candidates.rs ─────────────────────────

#[test]
fn tc_cand_01_shared_modality_empty_when_no_canonical() {
    let m = common::fresh_matrix();
    let mut u = m.get(common::default_student_id()).unwrap().clone();
    u.modalities_active = vec!["gaming".into(), "inexistente".into()];
    assert!(shared_modality_indices(&u).is_empty());
}

#[test]
fn tc_cand_02_shared_modality_follows_canonical_order_not_user_order() {
    let m = common::fresh_matrix();
    let mut u = m.get(common::default_student_id()).unwrap().clone();
    u.modalities_active = vec![ELO_MODALITY_ORDER[5].into(), ELO_MODALITY_ORDER[1].into()];
    assert_eq!(shared_modality_indices(&u), vec![1u8, 5u8]);
}

#[test]
fn tc_cand_03_elo_window_matches_bruteforce_oracle_at_boundaries() {
    let m = common::fresh_matrix();
    // Primera modalidad con ≥ 3 usuarios.
    let mi = (0..12).find(|i| m.modality_index(*i).len() >= 3).unwrap();
    let user = m.user_at(m.modality_index(mi)[0].idx);
    let r = user.elo_per_modality[mi];
    let slice = m.modality_index(mi);

    let min_pos = slice
        .iter()
        .filter(|e| m.user_at(e.idx).id != user.id)
        .map(|e| e.elo.abs_diff(r))
        .filter(|d| *d > 0)
        .min()
        .unwrap_or(1);

    for w in [0u16, min_pos.saturating_sub(1), min_pos, min_pos + 1, 200, u16::MAX] {
        let got: BTreeSet<u32> = elo_window(&m, user, mi as u8, w).into_iter().collect();
        let want: BTreeSet<u32> = slice
            .iter()
            .filter(|e| e.elo.abs_diff(r) <= w)
            .map(|e| m.user_at(e.idx).id)
            .filter(|id| *id != user.id)
            .collect();
        assert_eq!(got, want, "window={w}");
        assert!(!got.contains(&user.id), "no debe incluirse a sí mismo");
    }
}

#[test]
fn tc_cand_04_cold_start_has_no_duplicates_nor_self() {
    let m = common::fresh_matrix();
    let u = m.get(common::default_student_id()).unwrap();
    let ids = cold_start_candidates(&m, u);
    let uniq: BTreeSet<u32> = ids.iter().copied().collect();
    assert_eq!(ids.len(), uniq.len());
    assert!(!uniq.contains(&u.id));
}

#[test]
fn tc_cand_05_connectivity_admits_only_rejects_invisible() {
    common::init_config();
    let mut s = student_repository::load()[0].clone();
    s.connectivity_state = ConnectivityState::Active;
    assert!(connectivity_admits(&s));
    s.connectivity_state = ConnectivityState::Paused;
    assert!(connectivity_admits(&s));
    s.connectivity_state = ConnectivityState::Invisible;
    assert!(!connectivity_admits(&s));
}

// ───────────────────────── pipeline.rs ─────────────────────────

#[test]
fn tc_pipe_01_unknown_user_returns_empty() {
    let m = common::fresh_matrix();
    let r = match_against_matrix(&m, u32::MAX, &common::default_match_options());
    assert!(r.top_general.is_empty());
    assert!(!r.cold_start);
}

#[test]
fn tc_pipe_02_user_without_canonical_modalities_returns_empty() {
    let mut m = common::fresh_matrix();
    let base = student_repository::load()[0].clone();
    let mut s = common::make_synthetic_student(&base, u32::MAX - 10);
    s.modalities = vec![];
    m.upsert(s);
    let r = match_against_matrix(&m, u32::MAX - 10, &common::default_match_options());
    assert!(r.top_general.is_empty());
}

#[test]
fn tc_pipe_03_top_k_is_sorted_desc_truncated_and_excludes_self() {
    let m = common::fresh_matrix();
    let id = common::default_student_id();
    for k in [1usize, 3, 5] {
        let opts = MatchOptions { top_k_general: k, ..common::default_match_options() };
        let r = match_against_matrix(&m, id, &opts);
        assert!(r.top_general.len() <= k);
        assert!(r.top_general.windows(2).all(|w| w[0].general_score >= w[1].general_score));
        assert!(r.top_general.iter().all(|c| c.candidate_id != id));
    }
}

#[test]
fn tc_pipe_04_top_k_zero_yields_empty_lists() {
    let m = common::fresh_matrix();
    let opts = MatchOptions { top_k_general: 0, top_k_per_dimension: 0, ..common::default_match_options() };
    let r = match_against_matrix(&m, common::default_student_id(), &opts);
    assert!(r.top_general.is_empty());
    assert!(r.top_by_dimension.academic.is_empty());
    assert!(r.top_by_dimension.eros.is_empty());
}

#[test]
fn tc_pipe_05_min_score_above_cap_filters_everything() {
    let m = common::fresh_matrix();
    let opts = MatchOptions { min_general_score: 10.0, ..common::default_match_options() };
    let r = match_against_matrix(&m, common::default_student_id(), &opts);
    assert!(r.top_general.is_empty(), "ningún score puede superar 10.0");
}

#[test]
fn tc_pipe_06_scores_are_finite_and_within_cap() {
    let m = common::fresh_matrix();
    let cap = config::config().global.score_cap;
    let r = match_against_matrix(&m, common::default_student_id(), &common::default_match_options());
    for c in &r.top_general {
        assert!(c.general_score.is_finite() && c.general_score >= 0.0 && c.general_score <= cap);
    }
}

#[test]
fn tc_pipe_07_invisible_candidate_is_excluded_but_paused_is_kept() {
    let mut m = common::fresh_matrix();
    let base = student_repository::load()[0].clone();
    let (a, inv, paused) = (u32::MAX - 20, u32::MAX - 21, u32::MAX - 22);
    m.upsert(common::make_synthetic_student(&base, a));
    let mut s_inv = common::make_synthetic_student(&base, inv);
    s_inv.connectivity_state = ConnectivityState::Invisible;
    m.upsert(s_inv);
    let mut s_p = common::make_synthetic_student(&base, paused);
    s_p.connectivity_state = ConnectivityState::Paused;
    m.upsert(s_p);

    let opts = MatchOptions { top_k_general: 5000, ..common::default_match_options() };
    let r = match_against_matrix(&m, a, &opts);
    assert!(r.cold_start, "usuario nuevo sin historial → cold start");
    let ids: BTreeSet<u32> = r.top_general.iter().map(|c| c.candidate_id).collect();
    assert!(!ids.contains(&inv), "Invisible debe filtrarse");
    assert!(ids.contains(&paused), "Paused permanece (δ_con en intent)");
}

#[test]
fn tc_pipe_08_nu_elo_is_monotone_and_capped() {
    let m = common::fresh_matrix();
    let mut c = m.get(common::default_student_id()).unwrap().clone();
    let cap = config::config().global.score_cap;
    c.elo_per_modality[0] = 600;
    let low = apply_nu_elo_per_modality(0.5, &c, 0);
    c.elo_per_modality[0] = 1500;
    let mid = apply_nu_elo_per_modality(0.5, &c, 0);
    c.elo_per_modality[0] = 2400;
    let high = apply_nu_elo_per_modality(0.5, &c, 0);
    assert!(low < mid && mid < high);
    assert!(apply_nu_elo_per_modality(10.0, &c, 0) <= cap, "cap respetado");
    assert!(apply_nu_elo_per_modality(0.0, &c, 0).abs() < 1e-12, "valor frontera 0");
}

#[test]
fn tc_pipe_09_compose_general_score_bounded_over_sample_of_pairs() {
    common::init_config();
    let students = student_repository::load();
    let upper = config::config().global.score_upper_bound;
    for i in 0..30 {
        let (a, b) = (&students[i], &students[(i * 7 + 3) % students.len()]);
        let s = compose_general_score(a, b);
        assert!(s.is_finite() && (0.0..=upper).contains(&s), "par {i}: {s}");
    }
}

#[test]
fn tc_pipe_10_gender_boost_only_applies_to_opposite_gender_below_threshold() {
    common::init_config();
    let students = student_repository::load();
    let cfg = &config::config().global;
    let mut a = students[0].clone();
    let mut b = students[1].clone();
    common::mutate_gender(&mut a, Gender::Male);
    common::mutate_gender(&mut b, Gender::Male);
    let same = compose_general_score(&a, &b);
    common::mutate_gender(&mut b, Gender::Female);
    let opp = compose_general_score(&a, &b);
    if same < cfg.gender_boost_threshold {
        assert!((opp - same - cfg.gender_boost_amount).abs() < 1e-9);
    } else {
        assert!((opp - same).abs() < 1e-9);
    }
}

#[test]
fn tc_pipe_11_match_options_from_config_mirror_toml() {
    common::init_config();
    let o = MatchOptions::from_config();
    let c = &config::config().candidates;
    assert_eq!(o.elo_window, c.elo_window);
    assert_eq!(o.top_k_general, c.top_k_general);
    assert_eq!(o.top_k_per_dimension, c.top_k_per_dimension);
}

// ───────────────────────── result.rs ─────────────────────────

#[test]
fn tc_res_01_empty_result_serializes_with_five_empty_lists() {
    let j = serde_json::to_value(MatchResults::empty(7, true)).unwrap();
    assert_eq!(j["user_id"], 7);
    assert_eq!(j["cold_start"], true);
    assert_eq!(j["top_general"].as_array().unwrap().len(), 0);
    for k in ["academic", "personal", "intent", "behavior", "eros"] {
        assert_eq!(j["top_by_dimension"][k].as_array().unwrap().len(), 0, "{k}");
    }
}

// ───────────────────────── matrix.rs ─────────────────────────

#[test]
fn tc_mat_01_detect_drift_boundaries() {
    assert!(detect_drift(0, 0).is_none());
    assert!(detect_drift(10, 10).is_none());
    let msg = detect_drift(9, 10).unwrap();
    assert!(msg.contains('9') && msg.contains("10"));
    assert!(detect_drift(11, 10).is_some());
}

#[test]
fn tc_mat_02_upsert_new_inserts_and_existing_bumps_version() {
    let mut m = common::fresh_matrix();
    let n = m.len();
    let base = student_repository::load()[0].clone();
    let id = u32::MAX - 30;
    m.upsert(common::make_synthetic_student(&base, id));
    assert_eq!(m.len(), n + 1);
    assert_eq!(m.get(id).unwrap().version, 1);
    m.upsert(common::make_synthetic_student(&base, id));
    assert_eq!(m.len(), n + 1, "upsert idempotente en tamaño");
    assert_eq!(m.get(id).unwrap().version, 2);
}

#[test]
fn tc_mat_03_indices_are_sorted_after_bootstrap() {
    let m = common::fresh_matrix();
    for mi in 0..12 {
        assert!(m.modality_index(mi).windows(2).all(|w| (w[0].elo, w[0].idx) <= (w[1].elo, w[1].idx)));
        assert!(m.modality_active_ids(mi).windows(2).all(|w| w[0] <= w[1]));
    }
}

#[test]
fn tc_mat_04_save_load_round_trip_preserves_users() {
    let m = common::fresh_matrix();
    let path = common::unique_test_path("sqa_rt");
    m.save_to(&path).unwrap();
    let l = UserMatrix::load_from(&path).unwrap();
    assert_eq!(l.len(), m.len());
    let id = common::default_student_id();
    assert_eq!(l.get(id).unwrap().elo_per_modality, m.get(id).unwrap().elo_per_modality);
    common::cleanup_test_path(&path);
}

#[test]
fn tc_mat_05_load_missing_file_is_not_found() {
    common::init_config();
    let e = UserMatrix::load_from("target/test_data/__no_existe__.bin").unwrap_err();
    assert_eq!(e.kind(), std::io::ErrorKind::NotFound);
}

#[test]
fn tc_mat_06_load_garbage_and_wrong_schema_are_invalid_data() {
    let m = common::fresh_matrix();
    let garbage = common::unique_test_path("sqa_garbage");
    std::fs::write(&garbage, b"no es bincode").unwrap();
    assert_eq!(UserMatrix::load_from(&garbage).unwrap_err().kind(), std::io::ErrorKind::InvalidData);

    let path = common::unique_test_path("sqa_schema");
    m.save_to(&path).unwrap();
    let mut bytes = std::fs::read(&path).unwrap();
    bytes[..4].copy_from_slice(&(SCHEMA_VERSION + 98).to_le_bytes());
    std::fs::write(&path, bytes).unwrap();
    assert_eq!(UserMatrix::load_from(&path).unwrap_err().kind(), std::io::ErrorKind::InvalidData);
    common::cleanup_test_path(&garbage);
    common::cleanup_test_path(&path);
}

#[test]
fn tc_mat_07_load_or_bootstrap_missing_creates_snapshot() {
    common::init_config();
    let path = common::unique_test_path("sqa_boot");
    let m = UserMatrix::load_or_bootstrap(&path);
    assert!(!m.is_empty());
    assert!(std::path::Path::new(&path).exists());
    common::cleanup_test_path(&path);
}

#[test]
fn tc_mat_08_replay_empty_is_noop() {
    let mut m = common::fresh_matrix();
    assert!(m.replay_events(&[]).is_empty());
}

#[test]
fn tc_mat_09_replay_unknown_modality_and_unknown_users_are_skipped() {
    let mut m = common::fresh_matrix();
    let id = common::default_student_id();
    let evs = [
        ev(id, id + 1, "gaming", ActionKind::Like, 1),
        ev(u32::MAX, id, "eros", ActionKind::Like, 2),
        ev(id, u32::MAX, "eros", ActionKind::Like, 3),
    ];
    assert!(m.replay_events(&evs).is_empty());
}

#[test]
fn tc_mat_10_replay_like_moves_only_target_and_match_moves_both() {
    let mut m = common::fresh_matrix();
    let students = student_repository::load();
    let (a, b) = (u32::MAX - 40, u32::MAX - 41);
    m.upsert(common::make_synthetic_student(&students[0], a));
    m.upsert(common::make_synthetic_student(&students[1], b));
    let mod_name = ELO_MODALITY_ORDER[0];
    let mi = 0usize;
    let (ra0, rb0) = (m.get(a).unwrap().elo_per_modality[mi], m.get(b).unwrap().elo_per_modality[mi]);
    assert_eq!((ra0, rb0), (1500, 1500));

    let audit = m.replay_events(&[ev(a, b, mod_name, ActionKind::Like, 1)]);
    assert_eq!(audit.len(), 1);
    assert_eq!(m.get(a).unwrap().elo_per_modality[mi], 1500, "actor no cambia");
    assert!(m.get(b).unwrap().elo_per_modality[mi] > 1500, "like sube al target");

    let audit = m.replay_events(&[ev(a, b, mod_name, ActionKind::Match, 2)]);
    assert_eq!(audit.len(), 2, "match emite dos entradas simétricas");
    assert!(m.get(a).unwrap().elo_per_modality[mi] > 1500);
}

#[test]
fn tc_mat_11_replay_pass_decreases_target_and_ratings_stay_clamped() {
    let mut m = common::fresh_matrix();
    let students = student_repository::load();
    let (a, b) = (u32::MAX - 50, u32::MAX - 51);
    m.upsert(common::make_synthetic_student(&students[0], a));
    m.upsert(common::make_synthetic_student(&students[1], b));
    let cfg = &config::config().elo;
    let evs: Vec<RawEvent> = (0..400).map(|i| ev(a, b, ELO_MODALITY_ORDER[0], ActionKind::Pass, i)).collect();
    m.replay_events(&evs);
    let r = m.get(b).unwrap().elo_per_modality[0];
    assert!(r < 1500);
    assert!(r >= cfg.rating_min, "no baja del mínimo configurado");
}

// ───────────── casos añadidos tras el primer reporte de cobertura ─────────────

#[test]
fn tc_pipe_12_legacy_nu_elo_for_candidate_is_capped_and_non_negative() {
    common::init_config();
    let cap = config::config().global.score_cap;
    let id = common::default_student_id();
    let v = matching_service::matching::pipeline::apply_nu_elo_for_candidate(0.6, id);
    assert!((0.0..=cap).contains(&v));
    // usuario sin historial → `get_or_default`, no debe hacer panic
    let v2 = matching_service::matching::pipeline::apply_nu_elo_for_candidate(0.6, u32::MAX);
    assert!(v2.is_finite());
}

#[test]
fn tc_pipe_13_eros_branch_is_taken_when_both_have_eros() {
    common::init_config();
    let students = student_repository::load();
    let (mut a, mut b) = (students[0].clone(), students[1].clone());
    common::mutate_for_eros_pair(&mut a);
    common::mutate_for_eros_pair(&mut b);
    let with_eros = compose_general_score(&a, &b);
    a.modalities.retain(|m| m != "eros");
    let without = compose_general_score(&a, &b);
    assert!(with_eros.is_finite() && without.is_finite());
    let upper = config::config().global.score_upper_bound;
    assert!(with_eros <= upper && without <= upper);
}

#[test]
fn tc_mat_12_configured_path_is_non_empty() {
    common::init_config();
    assert!(!UserMatrix::configured_path().is_empty());
}

// ───────────── regresión del defecto F-REL-1 ─────────────

/// F-REL-1 (corregido): un usuario sin `personality_traits` hacía `panic!()`
/// en `dimensions::personal`. Ahora aporta afinidad de personalidad 0 y el
/// pipeline responde con normalidad, tanto para él como para quienes lo
/// tienen entre sus candidatos.
#[test]
fn tc_pipe_14_user_without_traits_does_not_break_the_pipeline() {
    let mut m = common::fresh_matrix();
    let base = student_repository::load()[0].clone();
    let id = u32::MAX - 60;
    let mut s = common::make_synthetic_student(&base, id);
    s.personality_traits.clear();
    m.upsert(s);

    let opts = MatchOptions { top_k_general: 5000, ..common::default_match_options() };
    let own = match_against_matrix(&m, id, &opts);
    assert!(!own.top_general.is_empty());
    assert!(own.top_general.iter().all(|c| c.general_score.is_finite()));

    // Otro usuario cuyo conjunto de candidatos incluye al registro sin rasgos.
    let other = match_against_matrix(&m, common::default_student_id(), &opts);
    assert!(other.top_general.iter().any(|c| c.candidate_id == id));
}

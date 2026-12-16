//! 방해 금지와 펫 숨기기 (계획 4 Task 10).

use busypets::hotkey::{DND_MS, dnd_active, expire_dnd, pets_hidden, toggle_dnd};
use pet_engine::{AppConfig, load_config, save_config};

const T0: u64 = 1_765_000_000_000;

#[test]
fn dnd_expires_after_30_minutes() {
    let mut cfg = AppConfig::default();
    toggle_dnd(&mut cfg, T0);
    assert_eq!(DND_MS, 1_800_000);
    assert_eq!(cfg.dnd_until_ms, Some(T0 + 1_800_000));
    assert!(dnd_active(&cfg, T0));
    assert!(dnd_active(&cfg, T0 + DND_MS - 1));
    assert!(!dnd_active(&cfg, T0 + DND_MS));

    // 시간이 지나기 전에는 지우지 않고, 지나면 지운다(저장할 일이 생겼다고 알린다).
    assert!(!expire_dnd(&mut cfg, T0 + DND_MS - 1));
    assert_eq!(cfg.dnd_until_ms, Some(T0 + DND_MS));
    assert!(expire_dnd(&mut cfg, T0 + DND_MS));
    assert_eq!(cfg.dnd_until_ms, None);
    assert!(!expire_dnd(&mut cfg, T0 + DND_MS));
}

#[test]
fn dnd_survives_restart() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("config.toml");
    let mut cfg = AppConfig::default();
    toggle_dnd(&mut cfg, T0);
    save_config(&path, &cfg).unwrap();

    // 10분 뒤 다시 켬: 남은 20분을 지킨다.
    let mut again = load_config(&path);
    let now = T0 + 600_000;
    assert!(!expire_dnd(&mut again, now));
    assert!(dnd_active(&again, now));
    assert_eq!(again.dnd_until_ms, Some(T0 + DND_MS));

    // 40분 뒤 다시 켬: 이미 끝났다.
    let mut late = load_config(&path);
    assert!(expire_dnd(&mut late, T0 + 2_400_000));
    save_config(&path, &late).unwrap();
    assert_eq!(load_config(&path).dnd_until_ms, None);
}

#[test]
fn dnd_toggle_cancels_when_active() {
    let mut cfg = AppConfig::default();
    toggle_dnd(&mut cfg, T0);
    toggle_dnd(&mut cfg, T0 + 60_000);
    assert_eq!(cfg.dnd_until_ms, None);
    // 끝난 방해 금지가 남아 있으면 다시 30분을 건다.
    cfg.dnd_until_ms = Some(T0);
    toggle_dnd(&mut cfg, T0 + 1);
    assert_eq!(cfg.dnd_until_ms, Some(T0 + 1 + DND_MS));
}

#[test]
fn dnd_keeps_conflict_warnings() {
    // 방해 금지는 펫만 숨긴다. 충돌 경고 설정은 그대로다(스펙 8-8).
    let mut cfg = AppConfig::default();
    assert!(cfg.conflict_warnings);
    toggle_dnd(&mut cfg, T0);
    assert!(cfg.conflict_warnings);
    expire_dnd(&mut cfg, T0 + DND_MS);
    assert!(cfg.conflict_warnings);

    let mut off = AppConfig {
        conflict_warnings: false,
        ..AppConfig::default()
    };
    toggle_dnd(&mut off, T0);
    assert!(!off.conflict_warnings);
}

#[test]
fn pets_hidden_by_toggle_or_dnd() {
    let mut cfg = AppConfig::default();
    assert!(!pets_hidden(false, &cfg, T0));
    assert!(pets_hidden(true, &cfg, T0));
    toggle_dnd(&mut cfg, T0);
    assert!(pets_hidden(false, &cfg, T0 + 1));
    assert!(!pets_hidden(false, &cfg, T0 + DND_MS));
}

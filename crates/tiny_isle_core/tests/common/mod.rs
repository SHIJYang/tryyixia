//! Shared helpers for integration tests.
#![allow(dead_code)]

use tiny_isle_core::{BalanceConfig, ChapterDef, ChaptersConfig, parse_balance, parse_chapters};

pub const BALANCE_RON: &str = include_str!("../../../../assets/data/balance.ron");
pub const CHAPTERS_RON: &str = include_str!("../../../../assets/data/chapters.ron");

pub fn balance() -> BalanceConfig {
    parse_balance(BALANCE_RON).expect("balance.ron must parse")
}

pub fn chapters() -> ChaptersConfig {
    parse_chapters(CHAPTERS_RON).expect("chapters.ron must parse")
}

pub fn chapter(id: &str) -> ChapterDef {
    chapters().chapter(id).expect("chapter exists").clone()
}

pub fn standard() -> (BalanceConfig, ChapterDef) {
    (balance(), chapter("emerald_cove"))
}

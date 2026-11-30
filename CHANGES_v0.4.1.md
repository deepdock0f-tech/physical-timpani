# v0.4.1（2026-11-25）— 測定の目標値の作り直し（音は v0.4 と同じ）

- 目標値 `src/targets.rs` を、新しい参照録音（Dropbox「01 Timpani Mallet Hits Samples」の近接マイク・マレット、A#、p〜fff × 8 テイク）から作り直した。生成は `cargo run --release --bin make_targets -- --write`
- 標準テスト（`measure`）: 音程を録音の (1,1) 114.85 Hz に合わせ、強弱を p/mf/f/ff/fff の5つにした（ベロシティとの対応は推測）
- v0.4 の音は、新しい目標で範囲外 59 項目（PHYSICS.md §8）
- エンジン（`src/lib.rs`、`src/instrument.rs`）は変えていない

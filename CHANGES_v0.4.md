# v0.4 変更点（2026-11-24）— 音は v0.2・v0.3 と同じ

作業の場所を Claude Code に一本化するため、claude.ai 側にあった情報をすべてリポジトリに移した。

- CLAUDE.md を作業の入口として書き直した（読む順番、一番大事なこと、操作仕様、ルール）
- ROADMAP.md: これからの作業を優先順に。各作業の物理的な方針、確認方法、完了の条件。持ち主との進め方
- docs/DESIGN.md: claude.ai の設計書 v0.1 を書き出したもの（図は省略）
- docs/DEVLOG.md: 開発ログ。今後の記録はここに追記する
- analysis/sample_analysis.py・sample_modes.py: 録音のフォルダを引数（または TIMPANI_REF_DIR）で受け取るようにした。出力先はスクリプトの場所基準
- .gitignore を追加（target/、out*/、*.wav、refs/、.ref_dir、.venv/ を管理外に）

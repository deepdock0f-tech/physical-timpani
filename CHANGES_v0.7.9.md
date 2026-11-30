# v0.7.9（2026-11-29）
- CC19 = 0 でロールの速さを自動（強さに連動）に戻せるように。1〜127 で 6〜24 打/秒（前は 0 も速さの指定 = 6 打/秒で、CC では自動に戻せなかった）
- ベロシティと強さの対応を、持ち主の目安（ppp 10、pp 25、p 40、mf 70、f 90、ff 110、fff 120）に。同じベロシティでは前より強い音になる。120 以上は fff（持ち主の A/B で採用）
- それに合わせて Dynamic range の上限（natural）は 69 dB に

## 追記（2026-11-29、プラグイン本体は同じ）
- 他の Mac で試すための配布物: `build_and_install.command` が `dist/Physical Timpani.zip`（ad-hoc 署名済みの VST3 と `install.command`）を作る。
  他の Mac では zip を展開して `install.command` をダブルクリックすると、隔離属性を外してコピーし、署名し直す。開けないときはターミナルで `zsh ` + ドラッグ + Enter

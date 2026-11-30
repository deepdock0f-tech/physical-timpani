// Physical Timpani ユーザーマニュアル（原稿）
// PDF の作り方: typst compile docs/manual/manual.typ docs/manual/manual.pdf
// （macOS では brew install typst で入る）
// 記述は v0.7.9 のコード（plugin/src/lib.rs、plugin/src/gui.rs、src/instrument.rs、src/ensemble.rs）に合わせてある。
// 操作仕様を変えたら、この文書も同じコミットで直すこと。

#let version = "0.7.9"
#let date = "2026年11月29日"

#set document(title: "Physical Timpani ユーザーマニュアル", author: "Physical Timpani")
#set text(lang: "ja", font: ("Hiragino Sans", "Hiragino Kaku Gothic ProN", "Noto Sans CJK JP", (name: "DejaVu Sans", covers: "latin-in-cjk"), "IPAGothic"), size: 10pt)
// 和文の字間（和文の改行で空白を入れない、和文と欧文・半角括弧の間に空きを入れる）。cjk-spacer 0.2.1（MIT、ryuryu-ymj。初回のコンパイルで Typst が自動で取ってくる）
#import "@preview/cjk-spacer:0.2.1": cjk-spacer
#show: cjk-spacer
#set page(paper: "a4", margin: (x: 22mm, top: 22mm, bottom: 24mm),
  numbering: "1",
  footer: context {
    if counter(page).get().first() > 1 [
      #set text(size: 8pt, fill: luma(110))
      Physical Timpani v#version ユーザーマニュアル #h(1fr) #counter(page).display()
    ]
  })
#set par(justify: true, leading: 0.8em, first-line-indent: 0pt, spacing: 1.1em)
#set heading(numbering: "1.1")
#show heading.where(level: 1): it => block(above: 2.2em, below: 1em, sticky: true, text(size: 16pt, it))
#show figure: set block(breakable: false)
#show table: it => block(breakable: false, it)
#show heading.where(level: 2): it => block(above: 1.6em, below: 0.8em, sticky: true, text(size: 12pt, it))
#show heading.where(level: 3): it => block(above: 1.3em, below: 0.6em, sticky: true, text(size: 10.5pt, it))
#show raw.where(block: true): it => block(fill: luma(244), inset: 8pt, radius: 3pt, width: 100%, text(size: 8.5pt, it))
#show raw.where(block: false): it => text(size: 9pt, it)
#set table(stroke: 0.5pt + luma(170), inset: (x: 6pt, y: 5pt))
#show table.cell.where(y: 0): set text(weight: "bold")
#set table(fill: (x, y) => if y == 0 { luma(232) })

#let note(body) = block(fill: rgb("#f3efe6"), inset: 9pt, radius: 3pt, width: 100%, stroke: (left: 2.5pt + rgb("#b08a4a")), body)
#let ks(s) = box(stroke: 0.5pt + luma(120), inset: (x: 3pt, y: 1.5pt), radius: 2pt, text(size: 9pt, s))

// ---------------------------------------------------------------- 表紙
#page(numbering: none, footer: none)[
  #v(55mm)
  #text(size: 30pt, weight: "bold")[Physical Timpani]
  #v(4mm)
  #text(size: 16pt)[ユーザーマニュアル]
  #v(10mm)
  #line(length: 60%, stroke: 1pt + rgb("#b08a4a"))
  #v(6mm)
  #text(size: 11pt)[
    物理モデル（モード合成）によるティンパニ音源 \
    VST3 インストゥルメント（macOS / Apple Silicon）
  ]
  #v(1fr)
  #text(size: 10pt)[
    対象バージョン: v#version \
    #date
  ]
]

#outline(title: "目次", indent: auto, depth: 2)

// ---------------------------------------------------------------- 1
= はじめに

== この音源について
Physical Timpani は、録音（サンプル）を使わずに、膜・ケトルの中の空気・マレットの物理計算だけで音を作るティンパニ音源です。
打つたびに、膜の振動（多数の振動モード）、マレットと膜の接触、強く打ったときの張力の変化などを計算します。
そのため、同じ強さで続けて打っても、前の振動が残った膜を打つことになります（ロールの音もこの計算から出ます）。

- サイズ: 32・29・26・23・20 インチの 5 種類
- 1 つのプラグインで 1〜5 台のセットとして演奏できます（同じサイズを複数使うこともできます）
- マレット: Soft（柔らかいフェルト）、Medium、Hard、Wood（木）
- 出力: ステレオ 1 系統（全台をまとめて出力。台ごとに左右の位置を設定）

== 動作環境
#table(columns: (auto, 1fr),
  [項目], [内容],
  [OS / CPU], [macOS、Apple Silicon],
  [形式], [VST3 インストゥルメントのみ（AU・AAX・スタンドアロンはありません）],
  [DAW], [REAPER で動作を確認しています],
  [ビルド], [Rust 1.88 以上、Xcode のコマンドラインツール],
)

== 表記について
- 音名は C4 = 60（REAPER の初期設定）で書きます。C2 = 36、C1 = 24、C0 = 12 です。
- 「CC11」は MIDI のコントロールチェンジ 11 番です。CC の番号はすべて設定で変えられます（@sec-cc）。ここでは初期設定の番号で書きます。
- 画面とパラメータの名前は英語のまま書きます（例:「Dynamic range」）。

// ---------------------------------------------------------------- 2
= インストール <sec-install>

== 自動でビルドしてインストールする
+ ソースのフォルダにある `build_and_install.command` を Finder でダブルクリックします。
  「開けません」「開発元を確認できない」と止められたら、ターミナルで `zsh` と空白を打ってからファイルをドラッグし、Enter を押します。
+ ターミナルが開き、次を順に行います。
  - Rust（`cargo`）があるかを確かめ、1.88 より古ければ `rustup update stable` で更新
  - Xcode のコマンドラインツールがなければインストールを促して終了（入れてからもう一度実行）
  - `cargo xtask bundle phys_timpani --release` でビルド（初回は部品のダウンロードを含めて時間がかかります）
  - できた `Physical Timpani.vst3` を `~/Library/Audio/Plug-Ins/VST3/` にコピー（同じ名前の古い版は置き換え）し、手元用の署名（ad-hoc）を付ける
+ 「完了しました」と出たら、何かキーを押して閉じます。
+ REAPER を再起動します（起動中に入れ替えた場合は必ず再起動してください）。

Rust が入っていない場合は、先に次の手順の 1・2 を行ってください。

== 手動で行う場合
+ Xcode のコマンドラインツールを入れる（入っていれば不要）
  ```
  xcode-select --install
  ```
+ Rust を入れる（公式のインストーラー。質問には Enter で既定値を選ぶ）
  ```
  curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
  source "$HOME/.cargo/env"
  ```
+ ソースのフォルダに移動してビルドする
  ```
  cd ~/Projects/timpani        # ソースを置いた場所
  cargo xtask bundle phys_timpani --release
  ```
  成功すると `target/bundled/Physical Timpani.vst3` ができます。
+ VST3 のフォルダにコピーする
  ```
  mkdir -p ~/Library/Audio/Plug-Ins/VST3
  cp -R "target/bundled/Physical Timpani.vst3" ~/Library/Audio/Plug-Ins/VST3/
  ```

== 他の Mac に入れる（ビルドしない）
`build_and_install.command` は、ビルドのたびにソースのフォルダの `dist/` に、他の Mac 用の `Physical Timpani.zip` を作ります。
中身は署名（ad-hoc）済みの `Physical Timpani.vst3` と `install.command` です。Apple の開発者登録（Developer ID）はしていないので、
これは自分の Mac で試すためのものです（他の人に配ると、相手の Mac で同じ警告が出ます）。
+ zip を他の Mac にコピーし（AirDrop、USB、クラウドなど）、ダブルクリックで展開します。
+ 展開したフォルダの `install.command` をダブルクリックします。インターネット由来の印（隔離属性）を外し、
  `~/Library/Audio/Plug-Ins/VST3/` にコピーして、その Mac で署名を付け直します。
+ REAPER を再起動します（初めて入れた Mac では「Re-scan」も）。

`install.command` 自体が「開けません」「開発元を確認できません」と止められたときは、ターミナルを開き、
`zsh` と空白を1つ打ってから `install.command` をウィンドウにドラッグし、Enter を押します（毎回これでもかまいません）。
```
zsh ~/Downloads/Physical\ Timpani/install.command    # ドラッグするとこの形になる
```
VST3 を zip にせず直接コピーして「確認できないためゴミ箱に入れます」と出る場合も、同じフォルダに `install.command` を置いて実行するか、
ターミナルで次を実行します。
```
xattr -dr com.apple.quarantine ~/Library/Audio/Plug-Ins/VST3/"Physical Timpani.vst3"
codesign --force --deep -s - ~/Library/Audio/Plug-Ins/VST3/"Physical Timpani.vst3"
```
Apple Silicon の Mac 用のビルドです。Intel の Mac では読み込めません。

== REAPER で読み込む
+ 「Options → Preferences → Plug-ins → VST」で「Re-scan」を押します（新しく入れたときだけ）。
+ トラックの FX に「Physical Timpani」（VST3、インストゥルメント）を挿入します。
+ トラックの MIDI 入力を有効にするか、MIDI アイテムを置いて再生します。

読み込めない場合は、ターミナルで次を実行してから再スキャンしてください（自分でビルドしたものに署名を付け直します）。
```
codesign --force --deep -s - ~/Library/Audio/Plug-Ins/VST3/"Physical Timpani.vst3"
```

== 更新と削除
- *更新*: 新しいソースで同じ手順をもう一度行い、REAPER を再起動します。プロジェクトに保存した設定はそのまま読み込まれます。
- *削除*: `~/Library/Audio/Plug-Ins/VST3/Physical Timpani.vst3` を削除します。

// ---------------------------------------------------------------- 3
= まず音を出す

挿入した直後は、26 インチ 1 台、Pedal モード、Medium マレット、音程 A2 の状態です。

+ C2（36）以上のキーを弾きます。どのキーを弾いても同じ音程（A2）で鳴ります。ベロシティが打つ強さです。
+ 音程を変えるには、画面の Drums の行にある Pedal のツマミを回すか、パラメータ「Pedal」をオートメーションで動かします。
+ マレットは、画面の「Mallet」のボタンか、キースイッチ #ks[C0] Soft・#ks[D0] Medium・#ks[E0] Hard・#ks[F0] Wood で選びます。
+ ロールは、#ks[C1] を押しながら（ベロシティ 40 未満）、打撃キーを伸ばします。ノートの長さだけロールが続きます。2 打目以降の強さは CC11 で変えます。

#note[
  この音源の「音程」は、実際のティンパニと同じく膜の張力（ペダル）で決まります。
  Pedal モードでは、鍵盤のキーは「どの台を叩くか」を選ぶだけで、音程は選びません（@sec-pitch）。
]

// ---------------------------------------------------------------- 4
#pagebreak(weak: true)
= 画面

#figure(
  image("gui_5drums.png", width: 88%),
  caption: [画面（5 台のとき）],
)

画面は上から「Playing」（全台に共通の演奏の設定）、「Drums」（台ごとの設定）、「More settings」（畳んである細かい設定）の順に並んでいます。

== ツマミの操作
- 上下にドラッグして値を変えます。Shift を押しながらだと細かく動きます。
- ダブルクリックで初期値に戻ります。
- ツマミの下に今の値が表示されます。

== Playing
#table(columns: (auto, 1fr),
  [項目], [内容],
  [Mallet], [Soft・Medium・Hard・Wood。キースイッチ（@sec-mallet）とは、最後に操作した方が有効],
  [Position], [打点（@sec-position）。CC20 と同じもの],
  [Hand], [左右の手（@sec-position）。CC21 と同じもの],
  [Roll speed], [ロールの速さ（@sec-roll）。いちばん左が auto。CC19 と同じもの],
  [Roll dyn.], [ロールの 2 打目以降の強さ（@sec-roll）。CC11 と同じもの],
  [Distance], [聴く位置までの距離（@sec-distance）。下の「lowers level」で、距離に応じて音量も下げる],
  [Dyn. range], [最も弱い音と最も強い音の音量の幅（@sec-dynrange）],
  [Output], [出力の音量（−24〜+12 dB）],
)

パラメータと CC の両方がある項目（Position・Hand・Roll speed・Roll dyn.）は、最後に動かした方の値が使われます。

== Drums
#table(columns: (auto, 1fr),
  [項目], [内容],
  [Number], [台数（1〜5）。押すと、サイズ・担当音域・パン・ペダルがその台数の初期の組み合わせになります（@sec-multi）],
  [Mode], [Pedal（ペダルで音程）と Simple（ノート番号で音程）（@sec-pitch）],
  [Layout], [台の並べ方。German（奏者の左手側が小さい台。客席から見て右）と American（奏者の右手側が小さい台。客席から見て左）。ボタンにマウスを重ねると説明が出ます],
  [Reset pans], [全台のパンを並べ方の位置に戻す],
  [Reset pedals], [全台のペダルを、その台の音域の真ん中の半音に戻す],
  [Size], [台のサイズ（32"・29"・26"・23"・20"）],
  [Pan], [並べ方で決まる位置からのずれ（±3 m）。中央の「layout」がずれなし],
  [Pedal], [その台の音程。ツマミは半音ずつ動きます（セント単位はパラメータで入力）],
  [Keys (low – high)], [その台が受け持つキーの範囲。プルダウンで選びます。他の台と重なると赤くなります],
  [MIDI ch], [その台の MIDI チャンネル（範囲が重なるキーの振り分けに使います）],
  [Reset ranges], [全台の担当音域を、サイズごとの初期値に戻す],
)

== More settings
「More settings」を開くと、次の項目があります。

#table(columns: (auto, 1fr),
  [項目], [内容],
  [Pedal speed], [ペダルを動かしたとき、音程が追いつくまでの時間（0〜1000 ms、初期 40 ms）],
  [Simple retune], [Simple モードで、新しい音程に移る時間（0〜300 ms、初期 0 = すぐ）],
  [Cloth mute], [膜に布を置いたミュート（0〜1、初期 0）],
  [Hand mute], [膜に手を置いたミュート（0〜1、初期 0）],
  [Left hand], [左手の強さ（0.70〜1.00、初期 0.92）（@sec-position）],
  [Humanize], [打つごとのばらつき（0〜1、初期 0.35）],
  [Accent range], [ロールの締めの単打の増減の幅（0〜80、初期 40）（@sec-roll）],
  [Roll KS momentary below vel], [ロールのキースイッチで「押している間だけ」になるベロシティの上限（初期 40）],
  [CC roll dynamics など], [各 CC の番号（@sec-cc）],
)

画面の最下部には、キースイッチと Damp の割り当てが表示されています。

// ---------------------------------------------------------------- 5
#pagebreak(weak: true)
= 演奏

== 音程: Pedal モードと Simple モード <sec-pitch>

=== Pedal モード（初期設定）
実際のティンパニと同じく、音程は台ごとのペダルで決めます。

- 音程は、パラメータ「Pedal」（台 1）、「Pedal 2」〜「Pedal 5」（台 2〜5）で決まります。値は「A2 +3c」のように音名とセントで表示され、パラメータの入力欄には「A2」「Bb2」「F\#3」「A2 +3c」などの形で入力できます。
- C2（36）以上のキーが打撃キーです。1 台のときは、どのキーを押しても同じ音程です。複数台のときは、キーで叩く台を選びます（@sec-routing）。
- ペダルをオートメーションで動かすと、鳴っている途中でも音程が変わります（グリッサンド）。追いつく速さは「Pedal speed」です。
- ペダルで出せる音程は、台のサイズの音域とその上下 1 半音までです（@tbl-sizes）。その外の値にした場合は、限界の音程で止まり、画面のペダルの表示が「D2 → E2」のように赤で実際の音程を示します。

=== Simple モード
ノート番号で音程が決まります。キーを押すと、その音程に調律してから打ちます。
音程を移す時間は「Simple retune」（初期 0 = すぐ）です。台の音域とその上下 1 半音の外のキーは、限界の音程になります。

#figure(
  table(columns: (auto, auto, auto, auto),
    [サイズ], [音域], [ペダルの限界], [初期の担当音域（5 台のとき）],
    [32"], [D2–B♭2], [C\#2–B2], [D2–G2],
    [29"], [F2–D♭3], [E2–D3], [G\#2–B2],
    [26"], [A2–F3], [G\#2–F\#3], [C3–D3],
    [23"], [C3–A3], [B2–B♭3], [D\#3–F\#3],
    [20"], [E3–C4], [D\#3–C\#4], [G3–C4],
  ),
  caption: [サイズごとの音域],
) <tbl-sizes>

担当音域の初期値は、サイズの音域が重なる所を真ん中で分けたものです（@sec-routing）。

== 打つ強さ（ベロシティ）
ベロシティはマレットが膜に当たる速さに変換されます。音量だけでなく、接触の時間や強打での張力の変化も変わるので、音色も強さとともに変わります。
強さの目安は次のとおりです。

#table(columns: 8,
  [強さ], [ppp], [pp], [p], [mf], [f], [ff], [fff],
  [ベロシティ], [10], [25], [40], [70], [90], [110], [120],
)
ベロシティ 120 以上は、どれも fff と同じ強さです。

前の打から 0.3 秒以上あいた打は、右手から打ち始めます（ロールの後の単打も右手になります）。

== マレット <sec-mallet>
#table(columns: (auto, auto, 1fr),
  [キースイッチ], [マレット], [備考],
  [#ks[C0]（12）], [Soft], [柔らかいフェルト],
  [#ks[D0]（14）], [Medium], [初期設定],
  [#ks[E0]（16）], [Hard], [],
  [#ks[F0]（17）], [Wood], [木のスティック],
)
キースイッチは C2 より下のキーで、音は出ません。全台に共通です。画面の「Mallet」とは、最後に操作した方が有効です。

== ロール <sec-roll>
1 つのノートが、その長さのロールになります。

- *入れ方*: キースイッチ #ks[C1]（24）。ベロシティ 40 未満で押すと押している間だけ、40 以上で押すと押すたびに入／切が切り替わります（境目は「Roll KS momentary below vel」で変更可）。
- *始まり*: ロールが入っている間に打撃キーを押すとロールが始まります。ノートを押している途中でロールを入れた場合も、その時点から始まります。
- *強さ*: 最初の一打はノートのベロシティ。2 打目以降は、CC11（またはパラメータ「Roll dynamics」、最後に動かした方）の値を、一打ごとのベロシティとして使います。CC11 は出力の音量は変えません。クレッシェンドやディミヌエンドは CC11 で描きます。
- *速さ*: CC19（1〜127 で 6〜24 打/秒、0 で自動）またはパラメータ「Roll speed」（いちばん下が auto）。どちらも送らないとき、または CC19 が 0 か Roll speed が auto のとき、速さは CC11 の強さに連動して決まります（弱いと 9 打/秒、強いと 16 打/秒）。打つ間隔には Humanize に応じたばらつきが入ります。
- *終わり方*:
  - ノートを押したまま、ロールを切る（#ks[C1] を離す、またはトグルでもう一度押す）と、締めの単打を 1 つ打って終わります。
  - ロールが入ったままノートが終わると、締めの単打なしで止まります（膜はそのまま響きます）。
- *締めの単打の強さ*: CC11 の値に CC26 による増減を加えたものです。CC26 が 64 で増減なし、127 で +40、0 で −40（幅は「Accent range」）。締めの単打は、振動している膜を予備動作の小さい一打で叩くため、ff より強い打（ベロシティおよそ 111 以上）のざらつきの成分は入りません。

#note[
  同じ時刻にあるロールのキースイッチの離しとノートの終わりは、ノートの終わりが先に処理されます（@sec-order）。
  締めの単打を打たせたいときは、キースイッチをノートの終わりより少し前で離してください。
]

== 打点と左右の手 <sec-position>
- *打点*（CC20、パラメータ「Strike position」）: 0 = 中央寄り（半径の 30%）、64 = 通常の打点（半径の 75%）、127 = 縁寄り（半径の 95%）。値は「r/a 0.75」のように半径に対する割合で表示されます。
- *左右の手*（CC21、パラメータ「Hand」）: 43〜84 = 自動で交互、43 未満 = 左手だけ、84 超 = 右手だけ。
  左手は打点が少しずれ、マレットの速さが少し低くなります（「Left hand」初期 0.92 で約 5%）。
- *Humanize*: 打つごとのマレットの速さ（±8% × Humanize）・打点・ロールの間隔に、小さなばらつきを入れます。0 で毎回同じです。

== 止める・ミュート
- *Damp*（CC64）: 63 以下で手を膜に当てて響きを止め、64 以上で離します。CC64 を送らなければ止めません。全台共通です。CC 番号は「CC damp」で変えられます。
- *Hand mute*: 膜に手を置いた状態を 0〜1 で。オートメーションで動かせます（Damp 中は 1 として扱われます）。
- *Cloth mute*: 膜に布を置いた状態を 0〜1 で。

// ---------------------------------------------------------------- 6
#pagebreak(weak: true)
= 複数台のセット <sec-multi>

== 台数とサイズ
画面の「Number」で台数（1〜5）を選びます。押すと、次の組み合わせになります（その後、台ごとに「Size」で変えられます。同じサイズを複数使うこともできます）。

#table(columns: (auto, 1fr),
  [台数], [サイズ（台 1 から順に）],
  [1], [26"],
  [2], [29"・26"],
  [3], [29"・26"・23"],
  [4], [32"・29"・26"・23"],
  [5], [32"・29"・26"・23"・20"],
)
Number を押すと、担当音域はサイズの初期値に、パンは並べ方の位置に、ペダルは各台の音域の真ん中の半音に戻ります。

台数やサイズを変えると、新しい台を裏で計算して作り、1 秒ほどで切り替わります。その間は前の台で鳴り続けます。

== キーの振り分け <sec-routing>
複数台のとき、打撃キーは 1 台だけに届きます。どの台に届くかは次の順で決まります。どの MIDI チャンネルで送っても同じ規則です。

+ キーがある台の担当音域（Keys low – high）に入っていれば、その台へ。
+ 担当音域が重なっているキーは、ノートの MIDI チャンネルと同じチャンネルの台へ。そのような台がなければ、番号の小さい台へ。
+ どの担当音域にも入っていないキーは、ノートの MIDI チャンネルの台へ。そのような台がなければ、担当音域がいちばん近い台へ。

Pedal モードでは、キーは台を選ぶだけで、音程はその台のペダルです。Simple モードでは、キーで台と音程の両方が決まります。
キースイッチ・CC・ロールの状態は台ごとに分かれず、全台に共通です。ノートの終わりは、そのノートを受けた台に届きます。

1 台のときは、どのチャンネルのどの打撃キーもその台を叩きます。

#note[
  担当音域が重なっている台は、画面で赤く表示されます。重なりがあっても動きますが、意図しない台が鳴ることがあるので、
  重ならないように選ぶか、「Reset ranges」で初期値に戻してください。
]

== ペダル
ペダルは台ごとに 1 つです（「Pedal」= 台 1、「Pedal 2」〜「Pedal 5」= 台 2〜5）。DAW のオートメーションで台ごとに描きます。

== 並べ方とパン
- 「Layout」で並べ方を選びます。German（ドイツ式）は奏者の左手側が小さい台、右手側が大きい台で、客席から見ると小さい台が右になります。American（アメリカ式）はその逆で、奏者の左手側が大きい台（ピアノと同じく左が低い）、客席から見ると小さい台が左です。台はサイズの順に、約 0.85 m おきに並ぶものとして位置を決めます。
- 台ごとの「Pan」は、その位置からのずれです（±3 m）。「Reset pans」で全台をずれなしに戻します。
- 左右の広がりは、聴く位置から台を見込む角度で決まります。Distance が近いほど台どうしの左右差が大きく、遠いほど小さくなります（「close mic」のときは 1 m として扱います）。
- MIDI の CC10（パン）は使っていません。セット全体の左右の位置は、DAW のトラックのパンで調整してください。
- 台どうしの共鳴（叩いていない台が鳴ること）は、計算していません。

// ---------------------------------------------------------------- 7
= 距離と音量

== Distance <sec-distance>
聴く位置（マイクの位置）までの距離を 0〜10 m で決めます。

- いちばん下（0.2 m 未満）の「close mic」は、膜の近くのマイクの音です。
- 離すと、膜の近くでだけ聞こえる成分が消え、遠くまで届く放射の音に移ります。空気による高音の吸収も距離に応じて計算します。
- 0.2 m 以上では、舞台（幅 20 m・奥行き 15 m・高さ 12 m、台は奥の壁から 1.5 m）での床・壁・天井からの初期反射（3 回の反射まで）を加えます。長い残響は含まないので、リバーブと組み合わせて使います。
- 「lowers level」（パラメータ「Distance lowers level」、初期オフ）をオンにすると、距離に応じて音量も 1/距離 で下がります。オフのときは、距離を変えても音量はおおむね同じで、音色と反射だけが変わります。

== Dynamic range <sec-dynrange>
ベロシティ 1 とベロシティ 127 の音量の差（dB）を決めます。他の音源と音量の幅を合わせるためのもので、音色は変わらず、各打の音量だけが変わります。

- 範囲は 20〜69 dB。いちばん上の「natural (69 dB)」は、物理計算のままの幅です。
- ベロシティ 127 の音量は変わらず、それより弱い音が持ち上がります。強さによる音量の曲線の形はそのまま、dB で縮めます。
- 音量の基準は、打ってから 0.5 秒間の RMS（実効値）です。

== Output
出力の音量です（−24〜+12 dB、初期 0 dB）。音色は変わりません。

// ---------------------------------------------------------------- 8
#pagebreak(weak: true)
= MIDI の早見表

== キースイッチ
#table(columns: (auto, auto, 1fr),
  [キー], [ノート番号], [働き],
  [#ks[C0]], [12], [Soft],
  [#ks[D0]], [14], [Medium],
  [#ks[E0]], [16], [Hard],
  [#ks[F0]], [17], [Wood],
  [#ks[C1]], [24], [ロール（ベロシティ 40 未満で押している間だけ、40 以上で押すたびに入／切）],
  [C2 以上], [36〜], [打撃キー],
)
C2 より下の、上の表にないキーは何もしません。

== コントロールチェンジ <sec-cc>
#table(columns: (auto, auto, 1fr),
  [CC], [番号を変える設定], [働き],
  [CC11], [CC roll dynamics], [ロールの 2 打目以降の強さ（ベロシティとして使う）。出力の音量は変えない],
  [CC19], [CC roll speed], [ロールの速さ（1〜127 で 6〜24 打/秒）。0 または送らなければ自動],
  [CC20], [CC strike position], [打点（0 中央寄り、64 通常、127 縁寄り）],
  [CC21], [CC hand], [左右の手（43〜84 自動で交互、それ未満 左、それ超 右）],
  [CC26], [CC closing accent], [締めの単打の増減（64 = なし、0 = −40、127 = +40）],
  [CC64], [CC damp (63 or below)], [Damp（63 以下で止める、64 以上で離す）],
)
CC は全台に共通です。CC 番号の設定は「More settings」にあります。

== 同じ時刻の処理の順 <sec-order>
同じ時刻にある MIDI は、次の順に処理します。

+ CC
+ 打撃キーのノートオフ
+ キースイッチ
+ 打撃キーのノートオン

このため、ノートと同じ時刻に置いた CC やキースイッチ（マレットの切り替え、ロールの入）は、そのノートから効きます。
一方、ロールのキースイッチをノートの終わりと同じ時刻に離すと、ノートの終わりが先に処理され、締めの単打は打ちません。

// ---------------------------------------------------------------- 9
#pagebreak(weak: true)
= パラメータ一覧

DAW の標準のパラメータ画面やオートメーションに出る名前です。「自動化」は DAW のオートメーションで動かせるかどうかです。

#table(columns: (auto, auto, auto, auto),
  [名前], [範囲], [初期値], [自動化],
  [Mode], [Pedal (main) / Simple (note = pitch)], [Pedal], [可],
  [Number of drums], [1〜5], [1], [不可],
  [Pan layout], [German / American], [German], [不可],
  [Drum 1〜5 size], [32 / 29 / 26 / 23 / 20 inch], [26・29・23・32・20 \*], [不可],
  [Drum 1〜5 low / high], [auto、C2〜C5], [auto（サイズから）], [不可],
  [Drum 1〜5 MIDI channel], [1〜16], [台の番号], [不可],
  [Drum 1〜5 pan], [−3〜+3 m（layout = 0）], [layout], [可],
  [Pedal、Pedal 2〜5], [C2〜D4（台の限界で止まる）], [A2・G2・D3・E2・G3 \*], [可],
  [Pedal speed], [0〜1000 ms], [40 ms], [可],
  [Simple retune], [0〜300 ms], [0 ms], [可],
  [Mallet], [Soft felt / Medium / Hard / Wood], [Medium], [可],
  [Strike position], [r/a 0.30〜0.95], [r/a 0.75], [可],
  [Hand], [Left / Auto (alternate) / Right], [Auto], [可],
  [Cloth mute], [0〜1], [0], [可],
  [Hand mute], [0〜1], [0], [可],
  [Output], [−24〜+12 dB], [0 dB], [可],
  [Left hand strength], [0.70〜1.00], [0.92], [可],
  [Humanize], [0〜1], [0.35], [可],
  [Roll speed], [auto、6〜24 /s], [auto], [可],
  [Roll dynamics], [1〜127], [100], [可],
  [Dynamic range], [20〜69 dB], [natural (69 dB)], [可],
  [Distance], [close mic、0.2〜10 m], [close mic], [可],
  [Distance lowers level], [オン / オフ], [オフ], [可],
  [CC roll dynamics など 6 項目], [0〜127], [11・19・20・21・26・64], [不可],
  [Roll KS momentary below vel], [1〜127], [40], [不可],
  [Closing accent range], [0〜80], [40], [不可],
)
\* プラグインを挿入した直後の値です。画面の「Number」を押すと、サイズとペダルはその台数の組み合わせ（@sec-multi）になります。

// ---------------------------------------------------------------- 10
= 処理の重さ

1 台ごとに、膜の多数の振動モードを毎サンプル計算するため、一般的なサンプル音源より CPU を使います。

- 複数台のときは、台ごとに別のスレッドで並列に計算します。台数を増やしても 1 本のコアに集中しませんが、全体の負荷は台数に比例して増えます。
- 音切れ（プチッという音）が出るときは、オーディオのバッファサイズを大きく（256 サンプル以上）してください。REAPER の通常の書き出し（オフラインの Render）では、処理が間に合わないことによる音切れは起きません。
- プラグインの起動時と、サンプルレートを変えたときに、表の計算で 1 秒弱かかります。

// ---------------------------------------------------------------- 11
= 制限事項

- 対応は macOS（Apple Silicon）の VST3 だけです。
- 手元でビルドしてインストールします（@sec-install）。
- 長い残響は含みません（Distance で加わるのは初期反射だけです）。リバーブと組み合わせてください。
- 台どうしの共鳴は計算していません。
- MIDI の CC10（パン）・CC7（音量）は使いません。トラックのパンと音量で調整してください。

// ---------------------------------------------------------------- 12
= 困ったとき

#table(columns: (auto, 1fr),
  [症状], [確かめること],
  [他の Mac で「確認できないためゴミ箱に入れます」と出る], [ビルドした Mac の `dist/Physical Timpani.zip` を使い、`install.command` で入れる（インストールの章「他の Mac に入れる」）],
  [REAPER の一覧に出ない], [`~/Library/Audio/Plug-Ins/VST3/` に `Physical Timpani.vst3` があるか。「Re-scan」を押したか。読み込めない場合は `codesign` の行（インストールの章）を実行して再スキャン],
  [音が出ない], [C2（36）以上のキーを弾いているか（C2 より下はキースイッチ）。トラックの MIDI 入力が有効か。CC64 が 63 以下（Damp）になっていないか],
  [ペダルの表示と鳴る音程が違う], [ペダルの値が台の限界の外にあると、限界の音程で鳴ります。画面のペダルの表示が赤くなっていないか確かめ、台の音域の中に動かす。REAPER に古い Pedal のエンベロープが残っていないか],
  [意図しない台が鳴る], [担当音域（Keys low – high）が赤くなっていないか（重なり）。打ったキーがその台の範囲に入っているか],
  [ロールの最後に締めの単打が出ない], [ロールのキースイッチを、ノートの終わりより前に離しているか（@sec-order）],
  [ロールの終わりに思わぬ締めの単打が出る], [ノートより先にキースイッチを離していないか。締めなしにしたいときは、ノートを先に（または同じ時刻に）終える],
  [台数やサイズを変えた直後に前の音のまま], [新しい台は裏で作るので、1 秒ほどかかります],
  [音切れする], [バッファサイズを 256 サンプル以上に。台数を減らす],
)

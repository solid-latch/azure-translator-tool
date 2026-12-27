# Azure Translator Tool

[English](README.md) | **日本語**

純粋な Rust（`egui` / `eframe`）で実装された、軽量なネイティブ 64-bit Windows（`Windows 10 / 11`）向けデスクトップ翻訳・辞書・画面 OCR ユーティリティです。**Azure Translator Text API v3.0**（132 言語の翻訳および英語二言語辞書）と、**ローカル CPU 実行の ONNX 画面・クリップボード OCR**（`ocrs`、`PaddleOCR`、`manga-ocr`）を単一のポータブル `.exe` に統合しており、Electron・Python・外部 `onnxruntime.dll` なしでシステムトレイに常駐して動作します。

<p align="center">
  <img src="docs/images/Wide_History-On.png" width="820" alt="Azure Translator Tool — 左右分割ワークスペースとセッション翻訳履歴"><br>
  <sub>左右分割ワークスペース（文単位の対訳カード表示・時系列セッション履歴・月間 F0 クォータ文字数カウンター）</sub>
</p>

---

## 免責事項（非公式プロジェクト・BYOK・Azure 課金責任について）

- **非公式の個人オープンソースプロジェクト**: 本ソフトウェアは独立した個人開発のオープンソースプロジェクトであり、Microsoft Corporation とは一切関係がなく、同社の公認・提携・支援を受けたものではありません。
- **BYOK（Bring Your Own Key）方式と公式ドキュメント**: 翻訳および二言語辞書機能の利用には、利用者自身の Azure サブスクリプションで発行・管理する Microsoft Azure Translator API キーおよびリージョン設定が必要です（なお、**`OCR Only`（OCR のみ）モード**は Azure アカウントや API キーなしで完全オフラインで利用できます）。最新の利用規約・クォータ条件・料金体系については、必ず Microsoft 公式ドキュメントおよび料金ページをご確認ください。
  - Azure AI Translator 公式ドキュメント: https://learn.microsoft.com/ja-jp/azure/ai-services/translator/
  - Azure AI Translator 料金ページ: https://azure.microsoft.com/ja-jp/pricing/details/cognitive-services/translator/
- **Azure 契約および課金に関する自己責任**: Azure アカウントの作成、本人確認・クレジットカード登録、価格レベルの選択（例: `F0` と従量課金 `S1` の違いなど）、Azure Cost Management での予算・アラート設定、API キーの保管、および **Microsoft から請求されるすべての利用料金は、すべて利用者ご自身の責任となります**。
- **ローカル月間 2,000,000 文字カウンター（`usage.json`）の技術的制限**: アプリ内の月間 2,000,000 文字インジケーターおよびローカル送信ブロック機能（ハードガード）は、**クライアント側の簡易的なローカル推定値にすぎず、Azure での課金防止を保証するものではありません**。コード上、以下の 4 つの明確な境界があります。
  1. **現在のポータブルフォルダ内の記録のみを集計**: 同じフォルダ内の `usage.json` に記録された HTTP `200 OK` の課金対象リクエストのみを集計します。Azure Portal の課金 API とは連携しておらず、別の PC・別フォルダのコピー・同一キーを共有する外部アプリでの消費分は把握できません。
  2. **UTC 暦月での自動リセット**: 毎月 1 日 `00:00 UTC`（`YYYY-MM`）で自動リセットされるため、お使いの Azure サブスクリプションの請求サイクルと一致しない場合があります。
  3. **文字数カウント方式の差異**: ローカルでは正規化後テキストの Unicode スカラー値（Rust の `char` 数）を数えるため、Azure サーバー側の UTF-16 コード単位での課金計算とわずかに差異が生じる場合があります。
  4. **Azure 側の価格レベル設定には非連動**: Azure リソース側で従量課金プラン（`S1` など）が選択されている場合、ローカルの 2,000,000 文字カウンターの値にかかわらず、最初のリクエストから文字数に応じた料金が Microsoft より課金されます。
- **無保証・免責**: 本ソフトウェアは [MIT License](LICENSE) のもと、いかなる保証もない「現状有姿（`"AS IS"`）」で提供されます。作者および著作権者は、本ソフトウェアの使用に起因する API 利用料金、課金トラブル、その他いかなる損害についても一切の責任を負いません。

---

## 主な機能

### 軽量ネイティブ実行ファイルとシステムトレイ常駐
- 単一インスタンス起動制御およびプロシージャル生成マルチサイズアイコンを備えた、単一ファイルのネイティブ Windows GUI アプリケーションです。
- 既定でウィンドウを閉じるとシステムトレイへ格納され（`close_to_tray: true`）、トレイメニューから即時／遅延 OCR キャプチャ、使用中 OCR モデルの切り替え、常に手前に表示（Always-on-Top）、設定画面の呼び出しを行えます。
- 分割方向（`左右分割` / `上下分割`）の切り替えに対応し、レイアウトごとのウィンドウサイズとスプリッター比率を個別に保存します。
- ウィンドウ表示切り替え用・画面 OCR 起動用のグローバルホットキー（Win32 `RegisterHotKey` / `MOD_NOREPEAT`）に対応しています。他アプリとのショートカット競合を防ぐため、**初回起動時は未割り当て（無効）**になっています。

### 100% ローカル CPU 動作の ONNX 画面・クリップボード OCR（`OCR Only` オフライン対応）
- **マルチモニター対応の範囲選択キャプチャ**: Windows 仮想画面全体（`SM_XVIRTUALSCREEN..SM_CYVIRTUALSCREEN`）を対象にドラッグで範囲選択でき、キャプチャ中は自ウィンドウを自動的に一時退避します。
- **トレイカウントダウン付き遅延キャプチャ**: トレイメニューまたは入力欄 OCR ボタンの右クリックメニューから `1〜30` 秒（既定 `5` 秒）の遅延キャプチャを実行でき、トレイアイコン上に残り秒数のカウントダウンバッジをリアルタイム表示します（`Esc` キーまたはトレイメニューからキャンセル可能）。
- **`Ctrl+V` クリップボード画像 OCR**: クリップボードにテキスト（`CF_UNICODETEXT`）がなく画像データ（`PNG`、`image/png`、`CF_DIBV5`、`CF_DIB`）が入っている場合のみ自動的にローカル OCR を実行し、通常のテキスト貼り付け操作を妨げません。
- **純 Rust 製 CPU 推論エンジン**: 専用ワーカースレッド上で `ocrs` / `rten` によりローカル実行され、モデル切り替え時には前のセッションを解放してから読み込む単一モデル常駐管理により RAM 消費を抑えます。**キャプチャ画像やクリップボード画像が外部サーバーへ送信されることは一切ありません。**
- **`OCR Only`（OCR のみ）オフラインモード**: 入力バーの **`OCR Only`** トグルを有効にすると Azure API への通信をすべて遮断し、オフラインの画面テキスト抽出ツールとして単体利用できます（OCR 後の自動クリップボードコピーにも対応）。

### オンデマンド導入できる 6 種類の内蔵 OCR モデルプロファイル
実行ファイル本体にはモデル重みを同梱せず、`設定 -> OCR` から必要なモデルのみをダウンロードして利用・削除できます。

| モデル ID | エンジン | 対応文字・対象言語 | 概算サイズ |
| --- | --- | --- | ---: |
| `en-ocrs` *(既定)* | `ocrs` | 英語・ラテン文字（複雑背景やゲーム UI に強い標準モデル） | 約 12.2 MB |
| `ppocr-v6-tiny` | `paddle_ctc` | 49 言語 — 英語・欧州諸言語・中国語など *(日本語は非対応)* | 約 6.3 MB |
| `ppocr-v6-small` | `paddle_ctc` | 50 言語 — 日本語・英語・欧州諸言語・中国語など | 約 31.3 MB |
| `ppocr-v5-korean` | `paddle_ctc` | 韓国語（ハングル）+ 英数字 | 約 18.3 MB |
| `ppocr-v5-eslav` | `paddle_ctc` | ロシア語・ウクライナ語・ベラルーシ語（キリル文字）+ 英数字 | 約 12.7 MB |
| `manga-ocr-2025` | `manga_ocr` | 日本語特化（縦書き・ルビ飛ばし・漫画吹き出し・デザイン文字向け / コミット & SHA-256 固定） | 約 140.4 MB |

### 132 言語翻訳と英語二言語辞書のスマートルーティング
- Azure Translator の **132** 言語および原文自動判定（`auto`）に対応し、優先表示言語リストのカスタマイズ、自動スワップ先言語の設定、言語ペア固定（ロック）を備えています。
- 3 つのクエリモードを切り替えられます。
  - **`自動`（`Auto`）**: 英語（`en`）を含む言語ペアで短い単語や 1〜3 語の熟語を入力した場合、まず `/dictionary/lookup`（品詞別グループ・逆翻訳・オンデマンドの `/dictionary/examples` 例文取得）を検索し、該当項目がない場合は自動的に `/translate` へフォールバックします。文章は文単位アライメント（`includeSentenceLength=true`）付きの `/translate` へ直接送信されます。また、日本語のかな文字を含む自動判定入力では不要な `/detect` 呼び出しをローカルで省略します。
  - **`対訳翻訳のみ`（`SentenceOnly`）**: 単語入力でも辞書引きを行わず、常に文単位の対訳翻訳を実行します。
  - **`辞書引きのみ`（`DictionaryOnly`）**: 英語（`en`）を含む言語ペアの二言語辞書のみを検索します（自動フォールバックなし）。
- セッション中の出力を時系列で保持できるメモリ内履歴機能（`HistoryLog`）を備え、原文非表示のリーディング表示、ドラッグ＆ドロップによる並び替え、その場での再実行、削除の元に戻す（Undo）に対応しています。

| 上下分割コンパクト表示 ＆ 辞書モード | セッション履歴のリスト編集モード |
| :---: | :---: |
| <img src="docs/images/Compact_Dictionary-On.png" width="250" alt="上下分割コンパクト表示と英語二言語辞書モード"> | <img src="docs/images/Wide_History-On_Edit-On.png" width="477" alt="セッション履歴のリスト編集モード（ドラッグ＆ドロップ並び替え）"> |
| 品詞別グループ・逆翻訳・例文展開を備えた省スペースな上下分割の辞書引き表示 | ドラッグ＆ドロップによる履歴カードの並び替え・再実行・個別削除に対応した編集モード |

### 9 言語 UI ローカライズと Windows 標準フォントフォールバック
- アプリ UI 全体を以下の 9 言語に完全ローカライズしています。
  - `日本語` (`ja`)、`English` (`en`)、`简体中文` (`zh-Hans`)、`한국어` (`ko`)、`Русский` (`ru`)、`Deutsch` (`de`)、`Español` (`es`)、`Português (Brasil)` (`pt`)、`Français` (`fr`)
- 初回起動時に Windows の優先表示言語（`GetUserPreferredUILanguages` / `GetUserDefaultLocaleName`）を自動検出し、言語スクリプトに応じた Windows システムフォント（`Segoe UI`、`游ゴシック` / `メイリオ` / `BIZ UDゴシック` / `MS ゴシック`、`Microsoft YaHei`、`Malgun Gothic`）を自動構成します。

---

## ダウンロードと導入方法

1. **GitHub Releases からダウンロード**: [GitHub Releases](https://github.com/solid-latch/azure-translator-tool/releases) から最新版の `azure-translator-tool.exe` をダウンロードします（`.zip` リリースアーカイブで配布されている場合は展開して `azure-translator-tool.exe` を取り出してください）。
2. **書き込み可能な専用フォルダへ配置して起動**: インストーラー、Python 実行環境、外部の `onnxruntime.dll` はいずれも不要です。ユーザー権限で書き込み可能な専用フォルダ（個人用アプリフォルダやドキュメント配下の `azure-translator-tool/` など）を作成し、その中に `azure-translator-tool.exe` を配置して直接起動してください。実行時に `config.json`、`usage.json`、`models/` が実行ファイルと同じ場所に作成されるため、`Program Files` などの管理者保護されたシステムフォルダや、他のファイルが混在する共有の `Downloads`（ダウンロード）フォルダ内で単体のまま実行することは避けてください。
3. **SmartScreen 表示とソースからのビルド**: 未署名のリリースバイナリは、初回起動時に標準的な Windows SmartScreen の確認画面が表示される場合があります（詳細は下記の [Windows SmartScreen に関する案内](#windows-smartscreen-に関する案内) を参照）。手元でローカルコンパイルしたい場合は、末尾の [ソースコードからのビルド](#ソースコードからのビルド) を参照してください。

---

## 動作環境・ポータブル構成・アンインストール方法

### 対応 OS
- **64-bit Windows 10 / Windows 11**（`x86_64-pc-windows-msvc`）

### ポータブルファイル構成
書き込み権限のある任意のフォルダに `azure-translator-tool.exe` を配置して実行します。実行時に作成されるファイルはすべて `.exe` と同じフォルダ内に収まります。

```text
<app-folder>/
├── azure-translator-tool.exe
├── config.json                       # UI 設定・ホットキー・言語設定・Azure エンドポイント/リージョン（API キーは含まれません）
├── usage.json                        # ローカル UTC 月次文字数カウンター
└── models/
    ├── models_manifest_cache.json    # 外部カタログキャッシュ（任意のカスタム HTTPS カタログ URL を取得した場合のみ作成）
    └── <model_id>/                   # オンデマンド導入した OCR モデルフォルダ（.onnx、辞書/語彙ファイル、model_config.json）
```

- 翻訳および OCR のセッション履歴（`HistoryLog`）は**実行中のメモリ（RAM）内のみ**に保持され、ディスクへは一切保存されません。

### Windows SmartScreen に関する案内
配布用の単体 `.exe` には商用の Authenticode EV コード署名証明書が付与されていないため、初回起動時に Windows Defender SmartScreen の確認画面（「Windows によって PC が保護されました」）が表示される場合があります。その場合は `詳細情報` -> `実行` を選択するか、下記のビルド手順に従ってソースコードを確認のうえローカルでビルドしてご利用ください。

### クリーンアンインストール手順
1. Azure API キーを保存している場合は、`設定 -> API・クォータ` を開いて **保存済みキーを削除** をクリックします（または Windows 資格情報マネージャーの「Windows 資格情報」から `azure-translator-tool/azure_api_key` を削除します）。
2. システムトレイアイコンを右クリックし、**終了** をクリックします。
3. `<app-folder>/` フォルダごと削除します（レジストリ設定や `AppData` 配下へのファイル作成は行われません）。

---

## クイック使い方ガイド

### オフライン画面・クリップボード OCR（`OCR Only`）
1. `azure-translator-tool.exe` を起動し、`設定 -> OCR` を開きます。
2. 用途に合った OCR モデル（`en-ocrs`、`ppocr-v6-small`、`manga-ocr-2025` など）をダウンロードします。
3. 入力バーの **`OCR Only`** トグルを有効にします。
4. 入力バーの OCR ボタン、右クリック／トレイからの遅延キャプチャ、割り当てたグローバルホットキー、または画像をコピーした状態での `Ctrl+V` でテキストを抽出します。

### クラウド翻訳・二言語辞書（BYOK）
1. `設定 -> API・クォータ` を開きます。
2. Azure Translator のエンドポイント（既定値 `https://api.cognitive.microsofttranslator.com`）、リージョン（リージョン指定リソースの場合）、および API キーを入力し、**キーを保存** をクリックします。
3. 必要に応じて **接続テスト** をクリックし、疎通を確認します（課金文字数 0 の `/detect` リクエストで検証されます）。
4. **`OCR Only`** がオフであることを確認し、テキスト入力または OCR キャプチャ後に実行ボタンまたは `Enter` キー（`Enter で送信` オフ時は `Ctrl+Enter`）で翻訳・辞書検索を実行します。
5. ローカルの文字数カウンターを Azure Portal 上の実績値に合わせる場合は、`設定 -> API・クォータ` 内の **Portal 実績値で手動補正** または **リセット** を使用してください。

---

## プライバシーとセキュリティ

- **Windows 資格情報マネージャーによる API キー隔離**: Azure API キーは OS 標準の暗号化ストレージである Windows 資格情報マネージャー（`CRED_TYPE_GENERIC`、ターゲット名 `azure-translator-tool/azure_api_key`、`CRED_PERSIST_LOCAL_MACHINE`）にのみ保存されます。`config.json` には一切書き込まれず、画面上では既定でマスク表示され、HTTP・通信・JSON 解析エラー文字列からも `[REDACTED]` により自動秘匿化されます。
- **画像のローカル完結境界**: 画面キャプチャ画像およびクリップボード画像はローカル PC の CPU・メモリ内でのみ処理されます。翻訳・言語判定・辞書検索を実行する際も、設定された Azure Translator エンドポイントへ送信されるのは抽出後のプレーンテキストのみです。
- **最小限の通信先とゼロ・テレメトリ**: テレメトリ収集、アクセス解析、クラッシュレポート送信、バックグラウンドの自動アップデート確認は一切ありません。外部への HTTPS 通信は以下の場合に限定されます。
  1. 利用者が翻訳、言語判定、辞書検索・例文取得、または接続テストを実行した際の、設定済み Azure Translator v3.0 エンドポイント（既定 `https://api.cognitive.microsofttranslator.com`）への通信。
  2. 利用者が `設定 -> OCR` でモデルのダウンロードを明示的に実行した際の、内蔵 OCR モデル配布元（`https://ocrs-models.s3-accelerate.amazonaws.com/` および `https://huggingface.co/` 上の `PaddlePaddle/*`、`l0wgear/manga-ocr-2025-onnx`）への通信（および利用者が任意に設定・取得操作を行ったカスタム `https://` カタログ URL）。

---

## ソースコードからのビルド

### 前提環境
- **OS**: 64-bit Windows 10 または Windows 11
- **Rust ツールチェーン**: `x86_64-pc-windows-msvc`、Rust **1.94** 以降（Edition 2024 / `rten 0.28` の要求により MSRV `1.94`）
- **C++ ビルドツール**: Visual Studio Build Tools（MSVC C++ リンカー）
- **Windows SDK**: `rc.exe` を含む Windows 10 / 11 SDK（`build.rs` でプロシージャル生成マルチサイズ `.ico` リソースをコンパイルするために必須）

### ビルドおよびテスト手順

```powershell
git clone https://github.com/solid-latch/azure-translator-tool.git
cd azure-translator-tool

# リリース用ネイティブ Windows GUI 実行ファイルのビルド
cargo build --release

# ユニットテストおよびヘッドレス UI レイアウトテストの実行
cargo test
```

ビルド完了後、`target\release\azure-translator-tool.exe` にポータブル実行ファイルが生成されます。

---

## ライセンスおよびサードパーティ表記

- **アプリケーション本体ソースコード**: [MIT License](LICENSE)（`Copyright (c) 2026 solid-latch`）のもとで提供されます。
- **オンデマンド取得のサードパーティ製 OCR モデル**: 利用者の操作により外部からダウンロードされる OCR モデル重み・語彙・文字辞書ファイル（`ocrs`、`PaddlePaddle` PP-OCRv5 / PP-OCRv6、および `kha-white/manga-ocr` 由来の `l0wgear/manga-ocr-2025-onnx`）は本リポジトリには同梱されておらず、各配布元のライセンスおよび利用条件が適用されます。

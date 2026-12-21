# Linoa Native

Tauri 2 製の Linoa デスクトップ／モバイルシェルです。  
Studio NØSa による Linoa プロジェクトの一部で、AGPL-3.0-only で配布されます。

## 仕組み

- 初回起動時はローカルの「サーバー選択」ランチャーを表示します
- 選んだ Linoa サーバーの URL を専用ウィンドウで開き、そのサーバーが配信する Linoa Web クライアントをそのまま表示します
- 次回起動時は**最後に開いていたサーバーを自動で復元**します（`--selector` でランチャー起動、`--server <url>` でサーバー指定起動も可能）
- サーバー側のアップデートは自動的に反映されます（Web クライアントと同じ機能）
- 最近使ったサーバーはローカルに最大8件保存されます
- 同じサーバーを開いている間はログイン状態や E2EE 鍵なども Web クライアントのオリジン上に保存されます

### デスクトップ向け機能

- **単一インスタンス**: 二重起動すると既存ウィンドウをフォアグラウンドに表示します
- **ウィンドウ状態の保存**: サイズ・位置・最大化・フルスクリーン状態を次回起動時に復元します
- **システムトレイ常駐**: ウィンドウを閉じてもトレイに常駐し、トレイの左クリック / 「Show Linoa」で再表示します。完全終了はメニューまたはトレイの「Quit Linoa」
- **ネイティブ通知**: Web クライアントの `Notification` API をネイティブ OS 通知にブリッジします（通知クリックでウィンドウを表示）
- **外部リンクとナビゲーション制御**: 選択中のサーバーオリジン以外への遷移や `window.open` はアプリ内で開かず、既定ブラウザに渡します
- **権限ハンドリング**: 選択中のサーバーオリジンに対してのみマイク・カメラ・画面共有・通知・クリップボード読み取り・自動再生を許可します
- **macOS 権限設定**: マイク/カメラの用途説明（`Info.plist`）と entitlements を同梱しています

## 必要環境

- Node.js 20 以上 / npm
- Rust stable（`cargo`）
- デスクトップ
  - Windows: WebView2（Windows 10/11 は通常インストール済み）、MSVC Build Tools
  - macOS: Xcode Command Line Tools
  - Linux: WebKitGTK 4.1 などの Tauri 2 の依存パッケージ
- モバイル
  - Android: Android Studio / Android SDK / NDK / JDK 17 以上
  - iOS: macOS + Xcode（Windows / Linux ではビルド不可）

## 開発

```bash
npm install
npm run dev
```

## ビルド

```bash
# デバッグ実行ファイル
npm run build:debug

# リリース実行ファイルのみ（バンドルなし）
npm run build:no-bundle

# リリース + OS 用インストーラー
npm run build
```

主な出力先:

- デバッグ: `src-tauri/target/debug/linoa-native.exe`（Windows）
- リリース: `src-tauri/target/release/linoa-native.exe`（Windows）
- インストーラー: `src-tauri/target/release/bundle/`

## メニュー（デスクトップ）

| 操作 | ショートカット |
| --- | --- |
| Reload | `Ctrl/Cmd + R` |
| Toggle Fullscreen | `F11` |
| Open in Browser（現在のページを既定ブラウザで開く） | `Ctrl/Cmd + Shift + B` |
| Server Selector（サーバー選択に戻る） | `Ctrl/Cmd + Shift + O` |
| Check for Updates…（更新確認） | - |
| Quit Linoa（完全終了） | `Ctrl/Cmd + Q` |

## インストーラーと配布

Windows 向けは **NSIS インストーラー**（`bundle.targets = ["nsis"]`、WebView2 は `embedBootstrapper`）で生成します。

```bash
# リリースビルド（Windows は NSIS、macOS は dmg、Linux は appimage/deb/rpm）
TAURI_SIGNING_PRIVATE_KEY="secrets/updater.key" npm run build
```

Windows の出力例:
- `src-tauri/target/release/bundle/nsis/Linoa_0.2.0_x64-setup.exe`
- `src-tauri/target/release/bundle/nsis/Linoa_0.2.0_x64-setup.exe.sig`

### ビルド・検証状況

| プラットフォーム | ビルド方法 | 検証状況 |
| --- | --- | --- |
| Windows | ローカル（Windows）および GitHub Actions `windows-latest` で NSIS インストーラーを生成 | アプリ本体（debug/release）の起動・単一インスタンス・トレイル常駐・ネイティブ通知・前回サーバー復元は Windows 実機で確認済み。インストーラーによるサイレントインストール／アップグレードは未検証 |
| macOS (arm64 / x64) | GitHub Actions `macos-latest` ランナー上で `tauri build`（ローカルでは未ビルド） | **未検証**。DMG の生成のみ確認。署名・公証・実機起動は未確認 |
| Linux (AppImage / deb / rpm) | GitHub Actions `ubuntu-22.04` ランナー上で `tauri build`（ローカルでは未ビルド） | **未検証**。パッケージ生成のみ確認。実機での起動・WebKitGTK 依存関係・トレイ動作は未確認 |

> macOS / Linux 向け成果物は CI でのビルドが通っただけで、実際にインストール・起動・通話・通知等の動作確認は行っていません。また現時点の全ビルドはコード署名（Windows Authenticode / macOS Developer ID）未実施のため、OS の警告が表示される場合があります。

### 自動更新

`tauri-plugin-updater` を組み込んでいます。メニューの **Check for Updates…** から最新リリースを確認し、確認ダイアログ後にダウンロード・インストールします。更新先は GitHub Releases の Latest です:

```text
https://github.com/Linoa-pc/linoa-native/releases/latest/download/latest.json
```

更新署名の公開鍵は `src-tauri/tauri.conf.json` の `plugins.updater.pubkey` に設定済みです。**秘密鍵は `secrets/updater.key`（gitignore 済み）にあり、リポジトリへは絶対にコミットしません。** 秘密鍵を紛失すると今後の自動更新を配信できなくなります。GitHub リポジトリの Actions secrets に以下を登録してください:

- `TAURI_SIGNING_PRIVATE_KEY` — `secrets/updater.key` の内容
- `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` — 秘密鍵にパスワードを設定した場合のみ（workflow内のコメントを外して有効化）

### GitHub Releases（GitHub Actions）

`.github/workflows/release.yml` がタグ push（`v*`）または手動実行で Windows / macOS（arm64・x64）/ Linux をビルドし、**draft Release** を作成してインストーラーと `latest.json`、`.sig` をアップロードします。

```bash
git tag v0.2.0
git push origin v0.2.0
```

1. Actions の完了後、GitHub Releases の draft を確認
2. 問題なければ Publish release
3. 公開後、アプリの **Check for Updates…** と `latest.json` が新バージョンを認識します

### コード署名（任意・配布時に推奨）

- **Windows**: SignPath.io（OSS向け無料枠）、Azure Trusted Signing、またはコード署名証明書を取得し、`bundle.windows` の署名設定／CIの署名ステップを追加します。未署名だと SmartScreen の警告が出ます
- **macOS**: Apple Developer Program の Developer ID で署名・公証します。必要な Secrets は `.github/workflows/release.yml` 内のコメントを参照してください
- **Android / iOS**: ストア配布時はそれぞれの署名設定が必要です

## 起動オプション・保存データ（デスクトップ）

```bash
# サーバー選択ランチャーを強制表示
linoa-native --selector

# サーバーを指定して起動（`--server=<url>` 形式も可）
linoa-native --server https://linoa.example.com
```

- 最後に開いたサーバーはアプリデータディレクトリの `native-state.json` に保存されます
- ウィンドウ状態は同じくアプリ設定ディレクトリに保存されます

## モバイル

Android プロジェクトは `src-tauri/gen/android` に生成済みです。`ANDROID_HOME` / `NDK_HOME` と Android Studio 同梱の `JAVA_HOME` を設定してビルドします。

```bash
# 初回のみ（別環境では再生成が必要）
npm run android:init

# 開発・実機インストール
npm run android:dev

# デバッグAPK（arm64 のみ）
npx tauri android build --debug --apk --target aarch64

# リリースビルド
npm run android:build
```

デバッグAPKの出力例:

- `src-tauri/gen/android/app/build/outputs/apk/universal/debug/app-universal-debug.apk`

Android の `MainActivity` では `enableEdgeToEdge()` を有効にしているため、WebView はステータスバーの裏まで描画されます。クライアント側とランチャー側の CSS で `env(safe-area-inset-top/bottom)` を処理しています。Android の戻る操作では WebView の履歴をたどり、サーバー表示中に戻るとサーバー選択ランチャーへ戻ります。

iOS は macOS + Xcode が必須です。

```bash
npm run ios:init
npm run ios:dev
npm run ios:build
```

デスクトップ専用の Rust コードは `#[cfg(desktop)]` で分離してあり、モバイル向けにもコンパイルできます。

## ディレクトリ構成

```text
web/                  サーバー選択ランチャー（バンドルされるフロントエンド）
src-tauri/
  src/main.rs         エントリーポイント
  src/lib.rs          Tauri 初期化、トレイ、メニュー、通知ブリッジ、ナビゲーション制御
  build.rs            アプリコマンド権限（native_notify）のマニフェスト生成
  tauri.conf.json     アプリ設定・バンドル設定（モバイル用デフォルトウィンドウ含む）
  tauri.*.conf.json   デスクトップ用プラットフォーム設定（ウィンドウを Rust 側で生成）
  Info.plist / Entitlements.plist  macOS のマイク・カメラ権限設定
  capabilities/       Tauri 権限（ローカル用 + リモート通知ブリッジ用）
  icons/              アプリアイコン
```

## セキュリティメモ

- リモートの Linoa サーバーに公開している Tauri コマンドは通知ブリッジの `native_notify` のみです（`capabilities/remote-linoa.json`）。ローカルランチャー用の `capabilities/default.json` は `core:default` のみです
- 画面遷移は選択中のサーバーオリジンとローカルランチャーに制限されます。それ以外の http(s) リンク、`mailto:`、`tel:`、`window.open` はアプリ内で開かず既定ブラウザへ渡します
- Web クライアントの `Notification` API はネイティブ通知へ差し替えられますが、通知権限は信頼済みサーバーオリジンのみ許可します
- マイク・カメラ・画面共有などの WebView 権限は、選択中のサーバーオリジンに対してのみ許可します
- 外部ページをアプリ内で見たい場合はメニューの **Open in Browser** を使えます
- サーバー URL は `http://` / `https://` のみ受け付けます（スキーム省略時は `localhost` 系のみ `http://`、それ以外は `https://` を補完）
- ローカルデータの実体は各サーバーオリジンの WebView ストレージに保存されます

## ライセンス

AGPL-3.0-only。詳細は [LICENSE](LICENSE) を参照してください。

© Studio NØSa

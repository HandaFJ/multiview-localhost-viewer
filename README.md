# マルチビュー ローカルホストビュアー

<img width="1010" height="1928" alt="app" src="https://github.com/user-attachments/assets/6e96c482-c9e4-4adb-a12b-a993de22fb78" />

ローカルで稼働中の HTTP サーバーを検出し、サイトをポートごとの別ウィンドウで同時に表示するデスクトップアプリです (Tauri / Rust)。

## 特徴

- スキャン対象のポートを ToDo 形式で管理 (追加・有効/無効・削除・メモ)
- TCP 接続だけでなく HTTP 応答で稼働を判定 (ステータスコードは問いません)
- 稼働中のサイトを個別に、または選択してまとめて別ウィンドウで表示
- 開いているウィンドウは重複して作らず、前面に表示
- サーバーが 3 回連続で応答しないと、ウィンドウを自動で閉じて「停止」と表示
- フロントエンドは素の HTML/JS で、Node.js は不要

## 環境構築

### 1. OS ごとの依存関係

**Windows**

- [Microsoft C++ Build Tools](https://visualstudio.microsoft.com/visual-cpp-build-tools/) (「C++ によるデスクトップ開発」を選択)
- [WebView2 ランタイム](https://developer.microsoft.com/microsoft-edge/webview2/) (Windows 10 (1803 以降) と 11 は通常インストール済み)

**macOS**

```sh
xcode-select --install
```

**Linux (Debian / Ubuntu)**

```sh
sudo apt update
sudo apt install libwebkit2gtk-4.1-dev build-essential curl wget file \
  libxdo-dev libssl-dev libayatana-appindicator3-dev librsvg2-dev
```

その他の環境は [Tauri の公式手順](https://v2.tauri.app/start/prerequisites/) を参照してください。

### 2. Rust と Tauri CLI

[rustup](https://rustup.rs/) で Rust をインストールしてから、次を実行します。

```sh
cargo install tauri-cli --version "^2" --locked
```

### 3. 起動とビルド

リポジトリを clone し、そのフォルダで実行します。

```sh
cargo tauri dev      # 開発実行
cargo tauri build    # 配布用ビルド (出力先: src-tauri/target/release/)
```

## 使い方

1. ポート番号 (例: `3000`, `5173`) を追加します。
2. 「スキャン 」を押します。
3. 稼働中ポート一覧の「開く」または「まとめて開く」で表示します。

停止したポートは監視対象から外れます。サーバーを再起動したら再スキャンしてください。

## フォルダ構成

```
.
├── ui/                     # メイン画面 (フロントエンド)
│   ├── index.html
│   ├── main.js             # ToDo 管理、一覧表示、コマンド呼び出し
│   └── style.css
├── src-tauri/              # バックエンド (Rust)
│   ├── src/main.rs         # スキャン、監視、ウィンドウ管理
│   ├── capabilities/       # 権限設定 (メインウィンドウのみ)
│   ├── icons/              # アプリアイコン
│   ├── Cargo.toml
│   ├── build.rs
│   └── tauri.conf.json     # Tauri の設定
├── .gitignore
└── README.md
```

## 設定値

`src-tauri/src/main.rs` の定数で変更できます。

| 定数           | 内容                       | 初期値 |
| -------------- | -------------------------- | ------ |
| `TIMEOUT`      | HTTP タイムアウト          | 1000ms |
| `INTERVAL`     | 監視の間隔                 | 2 秒   |
| `MAX_FAILURES` | 停止と判定する連続失敗回数 | 3 回   |

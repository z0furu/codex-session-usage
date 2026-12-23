# Codex Session Usage

在 Codex CLI 裡直接看 Context、輸入與輸出 Token、快取命中率。按 **F6** 或輸入 `/session-usage` 展開用量面板，按 Esc 回到原本的草稿。

這是 z0furu 維護的非官方 [OpenAI Codex](https://github.com/openai/codex) Fork，以 Rust 實作，靈感來自 [session-usage](https://github.com/z0furu/session-usage)。查閱面板不會送出模型請求。

![Codex 原生用量狀態列](docs/session-usage-preview.png)

![F6 用量面板，新對話尚無紀錄](docs/session-usage-panel.png)

按 **1–7** 切換總覽、逐輪、代理、工具、專案、對話與事件。面板每 3 秒檢查本機紀錄。用量統計可包含子代理，逐輪費用依使用者設定的單價估算。

## 在 Apple Silicon Mac 建置

需備妥 Xcode Command Line Tools、rustup 與 Python 3.12。以下指令建置並執行本分支，保留原本的 `codex` 指令。

```sh
git clone --depth 1 --branch session-usage https://github.com/z0furu/codex-session-usage.git
cd codex-session-usage
rustup toolchain install 1.99.1 --profile minimal
./build-session-usage.sh
./codex-rs/target/codex-native-arm64
```

[操作方式、資料範圍與限制](SESSION-USAGE.md) · [Apache 2.0 授權](LICENSE) · [上游聲明](NOTICE)

## 上游 Codex 說明

下方為 OpenAI 原版文件，其中的官方套件不含本分支的用量面板。

<p align="center"><strong>Codex CLI</strong> is a coding agent from OpenAI that runs locally on your computer.
<p align="center">
  <img src="https://github.com/openai/codex/blob/main/.github/codex-cli-splash.png" alt="Codex CLI splash" width="80%" />
</p>
</br>
If you want Codex in your code editor (VS Code, Cursor, Windsurf), <a href="https://developers.openai.com/codex/ide">install in your IDE.</a>
</br>If you want the desktop app experience, run <code>codex app</code> or visit <a href="https://chatgpt.com/codex?app-landing-page=true">the Codex App page</a>.
</br>If you are looking for the <em>cloud-based agent</em> from OpenAI, <strong>Codex Web</strong>, go to <a href="https://chatgpt.com/codex">chatgpt.com/codex</a>.</p>

---

## Quickstart

### Installing and running Codex CLI

Run the following on Mac or Linux to install Codex CLI:

```shell
curl -fsSL https://chatgpt.com/codex/install.sh | sh
```

Run the following on Windows to install Codex CLI:

```shell
powershell -ExecutionPolicy ByPass -c "irm https://chatgpt.com/codex/install.ps1 | iex"
```

The standalone installers download from `https://releases.openai.com/codex` by default and fall back to GitHub Releases if a metadata or asset download is unavailable. To force GitHub Releases, set `CODEX_INSTALLER_USE_RELEASES_OPENAI_COM` to `false` (`0` and `no` are also accepted):

```shell
curl -fsSL https://chatgpt.com/codex/install.sh | CODEX_INSTALLER_USE_RELEASES_OPENAI_COM=false sh
```

```powershell
$env:CODEX_INSTALLER_USE_RELEASES_OPENAI_COM='false'; irm https://chatgpt.com/codex/install.ps1 | iex
```

Codex CLI can also be installed via the following package managers:

```shell
# Install using npm
npm install -g @openai/codex
```

```shell
# Install using Homebrew
brew install --cask codex
```

Then simply run `codex` to get started.

<details>
<summary>You can also go to the <a href="https://github.com/openai/codex/releases/latest">latest GitHub Release</a> and download the appropriate binary for your platform.</summary>

Each GitHub Release contains many executables, but in practice, you likely want one of these:

- macOS
  - Apple Silicon/arm64: `codex-aarch64-apple-darwin.tar.gz`
  - x86_64 (older Mac hardware): `codex-x86_64-apple-darwin.tar.gz`
- Linux
  - x86_64: `codex-x86_64-unknown-linux-musl.tar.gz`
  - arm64: `codex-aarch64-unknown-linux-musl.tar.gz`

Each archive contains a single entry with the platform baked into the name (e.g., `codex-x86_64-unknown-linux-musl`), so you likely want to rename it to `codex` after extracting it.

</details>

### Using Codex with your ChatGPT plan

Run `codex` and select **Sign in with ChatGPT**. We recommend signing into your ChatGPT account to use Codex as part of your Plus, Pro, Business, Edu, or Enterprise plan. [Learn more about what's included in your ChatGPT plan](https://help.openai.com/en/articles/11369540-codex-in-chatgpt).

You can also use Codex with an API key, but this requires [additional setup](https://developers.openai.com/codex/auth#sign-in-with-an-api-key).

## Docs

- [**Codex Documentation**](https://developers.openai.com/codex)
- [**Contributing**](./docs/contributing.md)
- [**Installing & building**](./docs/install.md)
- [**Open source fund**](./docs/open-source-fund.md)

This repository is licensed under the [Apache-2.0 License](LICENSE).

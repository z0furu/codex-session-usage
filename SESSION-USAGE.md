# Codex CLI 本機用量版

此分支以 OpenAI Codex 的 rust-v0.180.0-alpha.5（58db1030）為基底。用量介面直接在 Rust TUI 中運作，無需 Node、Python 包裝器、外掛或網頁。官方原始碼的授權與原始聲明見 LICENSE 和 NOTICE。

## 操作

- 可直接執行建置產物。若要安裝成 `codex-native`，先確認 ~/.local/bin 在 PATH 中，再執行 `mkdir -p ~/.local/bin && cp -n codex-rs/target/codex-native-arm64 ~/.local/bin/codex-native`。執行 `codex-native resume` 可選取既有對話。沿用本機 Codex 設定與工作階段。這份建置獨立於官方 CLI 更新。
- 未自訂狀態列時，底部會顯示 Context、輸入、輸出、快取比例、模型及可用的費用或點數。已選定的自訂狀態列或 MCP provider 優先。
- 在一般輸入狀態按 F6（部分 Mac 使用 fn+F6），或輸入 `/session-usage`。按 1–7 或左右鍵切換總覽、逐輪、代理、工具、專案、對話、事件。上下鍵捲動，Esc、F6 或 q 收起。原有的 `/usage` 功能保留。
- 上方資訊取自目前對話的原生用量回報。下方分析讀取 CODEX_HOME 中的 sessions 和 archived_sessions，僅在開啟時每三秒檢查紀錄。使用 ID 去重，依 parent_thread_id 遞迴納入子代理，使用 root_turn_id 歸併輪次。★ 是 Token 最多的一輪。工具只計呼叫次數。對話與專案頁為全機歷史，依專案目錄末段名稱分組，同名會合併。
- 舊紀錄缺少 token_usage_record 時僅使用最後的 token_count 累計，無法重建逐輪明細。未落盤資料、遠端工作階段或無法讀取的紀錄可能缺少統計。事件、輪次採用紀錄中的 UTC 時間。
- 逐輪價格取自 ~/.config/codex-usage/rates.json（支援 XDG_CONFIG_HOME），格式為模型名稱對應每百萬 tokens 的一般輸入、快取輸入和輸出美元單價陣列。可沿用 `codex-usage rate` 設定。缺價時省略金額。變更單價後重新開啟面板。自訂估算與原生帳戶回報可能不同。

## 本機建置

Apple Silicon Mac 需安裝 Xcode Command Line Tools、Rust 1.99.1、Python 3.12。執行 `./build-session-usage.sh` 使用上游校驗過的 V8 預編譯套件及 Cargo 鎖檔。原始產物為 `codex-rs/target/debug/codex`，移除符號並在本機簽署後的版本為 `codex-rs/target/codex-native-arm64`。本機建置停用除錯符號以降低儲存需求。upstream 指向官方倉庫，本分支由 z0furu 維護。

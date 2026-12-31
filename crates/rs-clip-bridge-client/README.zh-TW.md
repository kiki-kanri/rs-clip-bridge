# rs-clip-bridge-client

[![crates.io](https://img.shields.io/crates/v/rs-clip-bridge-client)](https://crates.io/crates/rs-clip-bridge-client)
[![MSRV](https://img.shields.io/crates/msrv/rs-clip-bridge-client)](./Cargo.toml)
[![codecov][codecov-src]][codecov-href]
[![License][license-src]][license-href]

[English](./README.md) | 繁體中文

端對端加密的剪貼簿同步程式，支援 Linux（X11 和 Wayland）與 Windows，可同步文字、圖片、檔案和資料夾。程式碼也包含 macOS 的部分，但沒有測試過，也不提供執行檔。

- [✨ 版本紀錄](./CHANGELOG.md)

## 安裝

安裝前要先架好[伺服器](../rs-clip-bridge-server/README.zh-TW.md)，電腦上也要有 Git（Windows 請安裝 [Git for Windows](https://gitforwindows.org)，裡面就有 Git Bash）；Linux 還需要 `curl` 和 `unzip`。

Linux（x64、ARM64）請在終端機執行以下指令，Windows（x64）則在 Git Bash 執行。請不要加 `sudo`：

```bash
rm -rf /tmp/rs-clip-bridge &&
    git clone --depth 1 https://github.com/kiki-kanri/rs-clip-bridge /tmp/rs-clip-bridge &&
    /tmp/rs-clip-bridge/setup-client.sh
```

程式只會裝在目前使用者的帳號下。裝好後會問這是不是第一台裝置：

- **第一台**：選「是，建立新的同步群組」，輸入伺服器網址（例如 `clip.example.com`）和伺服器的驗證金鑰（架設時寫在 `.env` 的那組，有多組時擇一）。設定完可以直接顯示配對碼，給其他裝置用。
- **其他裝置**：選「否，用配對碼加入現有的同步群組」，再貼上配對碼。

之後想更新程式、修改設定或再看一次配對碼，重新執行同一段指令就好，完成後記得重新啟動程式。Windows 更新前要先關閉程式。下載到 `/tmp` 的檔案裝完就可以刪掉。

> [!WARNING]
> 配對碼裡有全部的金鑰，拿到的人可以讀取你同步的內容，也能把內容傳到你的剪貼簿，請勿外流。

### Windows ARM64

安裝程式不支援 Windows ARM64，需要手動安裝和設定，而且這個版本沒有在實機上測試過。

想試用的話，請到[最新版本](https://github.com/kiki-kanri/rs-clip-bridge/releases/tag/latest)下載 `rs-clip-bridge-client-aarch64-pc-windows-msvc.exe`，再到檔案所在的資料夾開啟 PowerShell。先依裝置執行 `create` 或 `join` 其中一個，成功時不會顯示訊息；接著執行最後一行開始同步，並讓視窗保持開啟：

```powershell
# 設定第一台裝置，出現提示時貼上驗證金鑰
.\rs-clip-bridge-client-aarch64-pc-windows-msvc.exe create wss://clip.example.com
# 設定其他裝置，出現提示時貼上配對碼
.\rs-clip-bridge-client-aarch64-pc-windows-msvc.exe join
# 顯示配對碼
.\rs-clip-bridge-client-aarch64-pc-windows-msvc.exe pairing-code
# 開始同步
.\rs-clip-bridge-client-aarch64-pc-windows-msvc.exe
```

要修改設定，請編輯 `%LOCALAPPDATA%\rs-clip-bridge\config.json`，再重新啟動程式。

## 使用方式

- **Windows**：開啟桌面捷徑，並讓視窗保持開啟。
- **Linux**：在桌面環境的終端機執行 `~/.local/bin/rs-clip-bridge-client`，並讓終端機保持開啟。
- **Linux 背景執行，或透過 SSH 啟動**：先在桌面環境的終端機執行 `echo $DISPLAY`，如果結果不是 `:0`，請把下面指令中的 `:0` 改成顯示的結果：

  ```bash
  # 啟動
  systemd-run --user --collect --unit=rs-clip-bridge --setenv=DISPLAY=:0 ~/.local/bin/rs-clip-bridge-client
  # 看 log
  journalctl --user -u rs-clip-bridge -f
  # 停止
  systemctl --user stop rs-clip-bridge
  ```

重新開機後不會自動啟動，需要自己再開一次。

## 注意事項

- 複製當下有連線的裝置才會收到內容，之後才連上的不會補傳。
- 超過 100 MiB 的內容不會同步。想放寬的話，每台裝置的設定都要改，伺服器的 `RS_CLIP_BRIDGE_BLOB_MAX_BYTES` 和反向代理的上限則要設得比裝置的上限再高一些，因為實際上傳的大小可能比原始內容大。
- 一次複製的檔案和資料夾合計超過 10,000 個時不會傳送。符號連結會略過。
- 密碼管理器標記為機密的內容預設不會傳送，可以在設定中開啟。
- 收到的檔案放在快取目錄，請儘早貼上。程式啟動或收到新檔案時，會刪除超過一天的檔案，合計超過 1 GiB 時也會刪除較舊的，但最新收到的那一批會留著。
- 在 X11 和 GNOME 上，超過約 16 MiB 的文字和圖片無法貼上，檔案不受影響。
- 電腦從睡眠中喚醒後，第一次複製的內容可能不會同步。
- 有些檔案管理員無法貼上收到的檔案。
- Linux 通常無法解析 `.local` 結尾的伺服器名稱，請改用 IP 位址或 DNS 網域名稱。

## 解除安裝

先停止程式，再刪除以下項目：

| | Linux | Windows |
| --- | --- | --- |
| 程式 | `~/.local/bin/rs-clip-bridge-client` | `%LOCALAPPDATA%\Programs\rs-clip-bridge` 和桌面捷徑 |
| 金鑰和設定 | `~/.config/rs-clip-bridge` | `%LOCALAPPDATA%\rs-clip-bridge` |
| 收到的檔案 | `~/.cache/rs-clip-bridge` | `%LOCALAPPDATA%\rs-clip-bridge` |

## 授權

[MIT License](./LICENSE)

<!-- Badges -->
[codecov-href]: https://codecov.io/gh/kiki-kanri/rs-clip-bridge
[codecov-src]: https://codecov.io/gh/kiki-kanri/rs-clip-bridge/graph/badge.svg

[license-href]: https://github.com/kiki-kanri/rs-clip-bridge/blob/main/LICENSE
[license-src]: https://img.shields.io/github/license/kiki-kanri/rs-clip-bridge?colorA=18181b&colorB=28cf8d&style=flat

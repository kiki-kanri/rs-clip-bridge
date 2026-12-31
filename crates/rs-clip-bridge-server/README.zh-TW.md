# rs-clip-bridge-server

[![crates.io](https://img.shields.io/crates/v/rs-clip-bridge-server)](https://crates.io/crates/rs-clip-bridge-server)
[![MSRV](https://img.shields.io/crates/msrv/rs-clip-bridge-server)](./Cargo.toml)
[![codecov][codecov-src]][codecov-href]
[![License][license-src]][license-href]

[English](./README.md) | 繁體中文

[rs-clip-bridge](https://github.com/kiki-kanri/rs-clip-bridge/blob/main/README.zh-TW.md) 的伺服器，負責在裝置之間轉送端對端加密的剪貼簿資料。較大的內容會以加密狀態暫存約 10 分鐘。伺服器沒有解密用的金鑰，看不到內容。

- [✨ 版本紀錄](./CHANGELOG.md)

## 部署

用 `openssl rand -hex 32` 產生一組驗證金鑰，以 `RS_CLIP_BRIDGE_AUTH_KEYS=<金鑰>` 的格式寫進 `.env`，並在同一個目錄建立 `compose.yaml`：

```yaml
secrets:
  RS_CLIP_BRIDGE_AUTH_KEYS:
    environment: RS_CLIP_BRIDGE_AUTH_KEYS

services:
  rs-clip-bridge-server:
    image: 'kikikanri/rs-clip-bridge-server:latest'
    ports:
      - '127.0.0.1:8080:8080'
    restart: unless-stopped
    secrets:
      - RS_CLIP_BRIDGE_AUTH_KEYS
```

執行 `docker compose pull && docker compose up -d` 就會啟動，之後要更新也是用同一行指令。

伺服器前面一定要架支援 HTTPS 的反向代理，因為每次連線都會送出驗證金鑰，沒有加密就可能被攔截。以 nginx 為例，在網站的 `server` 區塊加入：

```nginx
location / {
    client_max_body_size 128m;
    proxy_http_version 1.1;
    proxy_pass http://127.0.0.1:8080;
    proxy_request_buffering off;
    proxy_set_header Connection "upgrade";
    proxy_set_header Upgrade $http_upgrade;
}
```

`client_max_body_size` 不能小於 `RS_CLIP_BRIDGE_BLOB_MAX_BYTES`。nginx 預設只有 1 MB，不調整的話，大一點的圖片和檔案都傳不了。如果有經過 Cloudflare 代理，免費方案單次上傳最多 100 MB，超過就會失敗。

## 設定

除了驗證金鑰，其他變數都要寫在 `compose.yaml` 中這個服務的 `environment`，只寫進 `.env` 不會生效。

| 環境變數 | 映像檔的預設值 | 說明 |
| --- | --- | --- |
| `RS_CLIP_BRIDGE_AUTH_KEYS` | （必填） | 可以使用的驗證金鑰，多組以逗號分隔 |
| `RS_CLIP_BRIDGE_BLOB_DIR` | `/tmp` | 暫存較大內容的目錄 |
| `RS_CLIP_BRIDGE_BLOB_MAX_BYTES` | `134217728`（128 MiB） | 單次上傳的大小上限 |
| `RS_CLIP_BRIDGE_BLOB_MAX_TOTAL_BYTES` | `1073741824`（1 GiB） | 所有暫存內容合計的大小上限 |
| `RS_CLIP_BRIDGE_HOST` | `0.0.0.0` | 監聽的位址 |
| `RS_CLIP_BRIDGE_PORT` | `8080` | 監聽的連接埠 |

伺服器正常運作時，`GET /health` 會回傳 200。

## 授權

[MIT License](./LICENSE)

<!-- Badges -->
[codecov-href]: https://codecov.io/gh/kiki-kanri/rs-clip-bridge
[codecov-src]: https://codecov.io/gh/kiki-kanri/rs-clip-bridge/graph/badge.svg

[license-href]: https://github.com/kiki-kanri/rs-clip-bridge/blob/main/LICENSE
[license-src]: https://img.shields.io/github/license/kiki-kanri/rs-clip-bridge?colorA=18181b&colorB=28cf8d&style=flat

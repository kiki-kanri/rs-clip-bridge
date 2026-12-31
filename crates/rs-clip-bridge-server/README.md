# rs-clip-bridge-server

[![crates.io](https://img.shields.io/crates/v/rs-clip-bridge-server)](https://crates.io/crates/rs-clip-bridge-server)
[![MSRV](https://img.shields.io/crates/msrv/rs-clip-bridge-server)](./Cargo.toml)
[![codecov][codecov-src]][codecov-href]
[![License][license-src]][license-href]

English | [繁體中文](./README.zh-TW.md)

Relay server for [rs-clip-bridge](https://github.com/kiki-kanri/rs-clip-bridge) that forwards end-to-end encrypted clipboard data between devices. It keeps large contents, still encrypted, for about 10 minutes and never has the keys to read them.

- [✨ Release Notes](./CHANGELOG.md)

## Deployment

Create an auth key with `openssl rand -hex 32` and put it in `.env` as `RS_CLIP_BRIDGE_AUTH_KEYS=<key>`, next to this `compose.yaml`:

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

Start or update it with `docker compose pull && docker compose up -d`.

Put a reverse proxy with HTTPS in front, because the auth key is sent with every connection. For nginx:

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

`client_max_body_size` has to allow `RS_CLIP_BRIDGE_BLOB_MAX_BYTES`; the nginx default of 1 MB blocks larger images and files. The free plan of Cloudflare's proxy allows 100 MB at most.

## Configuration

Except for the auth keys, set these under `environment` of the service in `compose.yaml`; `.env` alone has no effect.

| Variable | Default in the image | Description |
| --- | --- | --- |
| `RS_CLIP_BRIDGE_AUTH_KEYS` | (required) | Accepted auth keys, separated by commas |
| `RS_CLIP_BRIDGE_BLOB_DIR` | `/tmp` | Where large contents are stored |
| `RS_CLIP_BRIDGE_BLOB_MAX_BYTES` | `134217728` (128 MiB) | Largest single upload |
| `RS_CLIP_BRIDGE_BLOB_MAX_TOTAL_BYTES` | `1073741824` (1 GiB) | Space for all uploads together |
| `RS_CLIP_BRIDGE_HOST` | `0.0.0.0` | Address to listen on |
| `RS_CLIP_BRIDGE_PORT` | `8080` | Port to listen on |

`GET /health` returns 200 while the server is running.

## License

[MIT License](./LICENSE)

<!-- Badges -->
[codecov-href]: https://codecov.io/gh/kiki-kanri/rs-clip-bridge
[codecov-src]: https://codecov.io/gh/kiki-kanri/rs-clip-bridge/graph/badge.svg

[license-href]: https://github.com/kiki-kanri/rs-clip-bridge/blob/main/LICENSE
[license-src]: https://img.shields.io/github/license/kiki-kanri/rs-clip-bridge?colorA=18181b&colorB=28cf8d&style=flat

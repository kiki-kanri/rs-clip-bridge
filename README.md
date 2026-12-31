# rs-clip-bridge

English | [繁體中文](./README.zh-TW.md)

Clipboard sync for text, images, files, and folders between your Linux and Windows devices, with post-quantum end-to-end encryption through a self-hosted relay server.

| Crate | Description |
| --- | --- |
| [`rs-clip-bridge-server`](./crates/rs-clip-bridge-server) | Relay server, deployed with Docker; sees only encrypted contents. Set this up first |
| [`rs-clip-bridge-client`](./crates/rs-clip-bridge-client) | Runs on every device and syncs its clipboard |

## License

[MIT License](./LICENSE)

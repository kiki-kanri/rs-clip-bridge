# rs-clip-bridge

[English](./README.md) | 繁體中文

在自己的 Linux 和 Windows 裝置之間同步剪貼簿，文字、圖片、檔案、資料夾都可以。資料經由自架的伺服器轉送，全程端對端加密，並採用抗量子演算法。

| 套件 | 說明 |
| --- | --- |
| [`rs-clip-bridge-server`](./crates/rs-clip-bridge-server/README.zh-TW.md) | 負責轉送的伺服器，用 Docker 部署，只看得到加密後的內容。請先架設這個 |
| [`rs-clip-bridge-client`](./crates/rs-clip-bridge-client/README.zh-TW.md) | 裝在每台裝置上，負責同步剪貼簿 |

## 授權

[MIT License](./LICENSE)

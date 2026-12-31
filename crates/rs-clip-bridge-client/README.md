# rs-clip-bridge-client

[![crates.io](https://img.shields.io/crates/v/rs-clip-bridge-client)](https://crates.io/crates/rs-clip-bridge-client)
[![MSRV](https://img.shields.io/crates/msrv/rs-clip-bridge-client)](./Cargo.toml)
[![codecov][codecov-src]][codecov-href]
[![License][license-src]][license-href]

English | [繁體中文](./README.zh-TW.md)

End-to-end encrypted clipboard sync client for Linux (X11 and Wayland) and Windows, supporting text, images, files, and folders. The macOS code is untested and has no prebuilt executable.

- [✨ Release Notes](./CHANGELOG.md)

## Installation

Needs a running [server](../rs-clip-bridge-server) and Git, and on Linux also `curl` and `unzip`. For Linux (x64 and ARM64) and Windows (x64), run this in a terminal, or in Git Bash on Windows, without `sudo`:

```bash
rm -rf /tmp/rs-clip-bridge &&
    git clone --depth 1 https://github.com/kiki-kanri/rs-clip-bridge /tmp/rs-clip-bridge &&
    /tmp/rs-clip-bridge/setup-client.sh
```

The setup (in Traditional Chinese) installs the client for the current user, then asks whether this is the first device:

- **First option, first device**: enter the server address, such as `clip.example.com`, and one of its auth keys. It then offers to show the pairing code.
- **Second option, other devices**: paste the pairing code.

Run the same command again to update the client, change its settings, or show the pairing code, then restart the client. On Windows, close it before updating. The clone can be deleted afterwards.

> [!WARNING]
> The pairing code contains every key. Whoever has it can read what you sync and send contents to your clipboard.

### Windows ARM64

The setup does not support Windows ARM64, so install and configure the client manually. It has not been tested on a real device.

To try it, download `rs-clip-bridge-client-aarch64-pc-windows-msvc.exe` from the [latest release](https://github.com/kiki-kanri/rs-clip-bridge/releases/tag/latest), then open PowerShell in the folder of the file. Run either `create` or `join`, which print nothing on success, then the last command to start syncing, and keep the window open:

```powershell
# Set up the first device; paste the auth key when asked
.\rs-clip-bridge-client-aarch64-pc-windows-msvc.exe create wss://clip.example.com
# Set up another device; paste the pairing code when asked
.\rs-clip-bridge-client-aarch64-pc-windows-msvc.exe join
# Show the pairing code
.\rs-clip-bridge-client-aarch64-pc-windows-msvc.exe pairing-code
# Start syncing
.\rs-clip-bridge-client-aarch64-pc-windows-msvc.exe
```

To change the settings, edit `%LOCALAPPDATA%\rs-clip-bridge\config.json` and restart the client.

## Usage

- **Windows**: open the desktop shortcut and keep its window open.
- **Linux**: run `~/.local/bin/rs-clip-bridge-client` in a terminal of the desktop session and keep it open.
- **Linux in the background or over SSH**: replace `:0` if `echo $DISPLAY` in the desktop session shows something else:

  ```bash
  systemd-run --user --collect --unit=rs-clip-bridge --setenv=DISPLAY=:0 ~/.local/bin/rs-clip-bridge-client
  journalctl --user -u rs-clip-bridge -f
  systemctl --user stop rs-clip-bridge
  ```

The client does not start by itself after a reboot.

## Notes

- Only devices that are connected when you copy receive the content.
- Contents over 100 MiB are skipped. To raise the limit, change it in the settings of every device, and set the server and its reverse proxy somewhat higher, because an upload can be larger than its content.
- Copies with more than 10,000 files and folders in total are not sent, and symbolic links are left out.
- Contents that a password manager marks as secret are not sent unless enabled in the settings.
- Received files are kept in the cache directory, so paste them soon. When the client starts or receives files, it deletes files older than a day, and the oldest ones when they exceed 1 GiB in total, but always keeps the latest batch.
- On X11 and GNOME, text and images over about 16 MiB cannot be pasted. Files are not affected.
- The first copy after waking from sleep may be lost.
- Some file managers cannot paste received files.
- On Linux, `.local` server names usually do not resolve; use an IP address or a DNS name.

## Uninstallation

Stop the client, then delete:

| | Linux | Windows |
| --- | --- | --- |
| Client | `~/.local/bin/rs-clip-bridge-client` | `%LOCALAPPDATA%\Programs\rs-clip-bridge` and the desktop shortcut |
| Keys and settings | `~/.config/rs-clip-bridge` | `%LOCALAPPDATA%\rs-clip-bridge` |
| Received files | `~/.cache/rs-clip-bridge` | `%LOCALAPPDATA%\rs-clip-bridge` |

## License

[MIT License](./LICENSE)

<!-- Badges -->
[codecov-href]: https://codecov.io/gh/kiki-kanri/rs-clip-bridge
[codecov-src]: https://codecov.io/gh/kiki-kanri/rs-clip-bridge/graph/badge.svg

[license-href]: https://github.com/kiki-kanri/rs-clip-bridge/blob/main/LICENSE
[license-src]: https://img.shields.io/github/license/kiki-kanri/rs-clip-bridge?colorA=18181b&colorB=28cf8d&style=flat

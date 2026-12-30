// Usage: scripts/kit/run.sh scripts/setup-client.ts

import { userInfo } from 'node:os';

import { Command } from '@commander-js/extra-typings';
import {
    downloadGithubReleaseAsset,
    httpGet,
} from '@kikiutils/scripts-kit/download';
import {
    runInherited,
    runParsed,
} from '@kikiutils/scripts-kit/exec';
import { logger } from '@kikiutils/scripts-kit/logger';
import {
    assertInteractive,
    confirm,
    resolveValue,
} from '@kikiutils/scripts-kit/prompt';
import { Path } from '@kikiutils/shared/classes/path';
import { cryptoSha256 } from '@kikiutils/shared/crypto-hash';

/** The client's config.json. */
interface Config {
    max_content_bytes: number;
    pairing: {
        auth_key: string;
        server_url: string;
        sync_key: string;
    };
    sync_secrets: boolean;
}

const assetNames: Record<string, string> = {
    'linux-arm64': 'rs-clip-bridge-client-aarch64-unknown-linux-musl',
    'linux-x64': 'rs-clip-bridge-client-x86_64-unknown-linux-musl',
    'win32-x64': 'rs-clip-bridge-client-x86_64-pc-windows-msvc.exe',
};

const homeDir = new Path(userInfo().homedir);
const isWindows = process.platform === 'win32';
const localAppDataDir = new Path(process.env.LOCALAPPDATA ?? '');
const mebibyte = 1024 * 1024;

// The XDG spec ignores a relative path.
const xdgConfigDir = process.env.XDG_CONFIG_HOME?.startsWith('/') ? new Path(process.env.XDG_CONFIG_HOME) : homeDir.join('.config');

const configPath = (isWindows ? localAppDataDir : xdgConfigDir).join('rs-clip-bridge', 'config.json');
const executablePath = isWindows
    ? localAppDataDir.join('Programs', 'rs-clip-bridge', 'rs-clip-bridge-client.exe')
    : homeDir.join('.local', 'bin', 'rs-clip-bridge-client');

async function askServerUrl(defaultUrl?: string) {
    return await resolveValue({
        default: defaultUrl,
        message: '伺服器網址，例如 wss://clip.example.com',
        validate: (value) => /^wss?:\/\/[^\s/?#]+\/?$/.test(value) && URL.canParse(value) ? undefined : '請輸入 ws:// 或 wss:// 開頭的網址，不含路徑。',
    });
}

async function changeSettings() {
    const config = JSON.parse(await configPath.readFile('utf8')) as Config;
    config.pairing.server_url = await askServerUrl(config.pairing.server_url);
    const authKey = await resolveValue({
        message: '伺服器的驗證金鑰（留空表示不變）',
        required: false,
        secret: true,
    });

    config.pairing.auth_key = authKey?.trim() || config.pairing.auth_key;

    config.max_content_bytes = Number(await resolveValue({
        default: String(Math.ceil(config.max_content_bytes / mebibyte)),
        message: '單次同步的大小上限（MiB）',
        validate: (value) => /^[1-9]\d{0,4}$/.test(value) ? undefined : '請輸入 1 到 99999 的整數。',
    })) * mebibyte;

    config.sync_secrets = await confirm({
        default: config.sync_secrets,
        message: '同步從密碼管理器複製的密碼？',
    });

    await configPath.replaceFile(JSON.stringify(config, null, 2));
}

async function installClient(assetName: string) {
    // Not with fetchLatestGithubRelease, because GitHub does not count a prerelease as the latest release.
    const release = await httpGet<Parameters<typeof downloadGithubReleaseAsset>[0]>(
        'https://api.github.com/repos/kiki-kanri/rs-clip-bridge/releases/tags/latest',
        'fetch the latest release',
        { headers: { accept: 'application/vnd.github+json' } },
    );

    const installed = await executablePath.readFileIfExists();
    if (installed && release.assets.some(({ digest, name }) => name === assetName && digest === `sha256:${cryptoSha256(installed)}`)) {
        logger.info('程式已是最新版本。');
        return;
    }

    logger.info('正在下載程式...');
    const data = await downloadGithubReleaseAsset(release, assetName);
    await executablePath.parent.makeDirectory(0o755);
    try {
        await executablePath.replaceFile(data, 0o755);
    } catch (error) {
        // Windows does not replace the file of a running program.
        if (isWindows && installed) throw new Error(`無法更新 ${executablePath.value}，請關閉程式後重新執行。`, { cause: error });
        throw error;
    }

    logger.success(`已安裝到 ${executablePath.value}`);
}

async function offerShortcut() {
    // The desktop may be redirected, such as to OneDrive.
    const { stdout: desktopDir } = await runPowershell('[Console]::OutputEncoding = [Text.Encoding]::UTF8; [Environment]::GetFolderPath(\'Desktop\')');
    const shortcut = new Path(desktopDir, 'rs-clip-bridge.lnk');
    if (await shortcut.exists() || !await confirm({ message: '建立桌面捷徑？' })) return;

    // Without `pause`, the window would close at once and take an error with it.
    await runPowershell(
        `$shortcut = (New-Object -ComObject WScript.Shell).CreateShortcut($env:SHORTCUT); $shortcut.TargetPath = $env:ComSpec; $shortcut.Arguments = '/c ""' + $env:EXECUTABLE + '" || pause"'; $shortcut.Save()`,
        {
            EXECUTABLE: executablePath.value,
            SHORTCUT: shortcut.value,
        },
    );

    logger.success(`已建立捷徑 ${shortcut.value}`);
}

async function pair() {
    const method = await resolveValue({
        choices: [
            'create',
            'join',
        ],
        message: '第一台裝置輸入 create，加入現有裝置輸入 join',
    });

    const args = method === 'create'
        ? [
            'create',
            await askServerUrl(),
        ]
        : ['join'];

    const secret = await resolveValue({
        message: method === 'create' ? '伺服器的驗證金鑰' : '配對碼',
        secret: true,
    });

    // The client refuses to replace a configuration.
    const backupPath = configPath.withName('config.json.old');
    const hasConfig = await configPath.exists();
    if (hasConfig) await configPath.rename(backupPath);
    // Not thrown, to restore the old configuration first.
    const {
        failed,
        shortMessage,
        stderr,
    } = await runParsed({
        input: secret,
        reject: false,
    })`${executablePath.value} ${args}`;

    if (failed) {
        if (hasConfig) await backupPath.rename(configPath);
        throw new Error(`設定失敗：${stderr || shortMessage}`);
    }

    // One left by an interrupted run may hold the only copy of its sync key.
    if (hasConfig) await backupPath.remove();
    logger.success('裝置設定完成。');
    if (method === 'create') logger.info('新增其他裝置：在此重新執行並選 show-code 取得配對碼，再到新裝置執行並選 join。');
}

async function runPowershell(command: string, env: Record<string, string> = {}) {
    return await runParsed({ env })`powershell.exe -NoProfile -NonInteractive -Command ${command}`;
}

new Command()
    .description('為目前的使用者安裝並設定剪貼簿同步程式。重新執行可更新程式、修改設定或顯示配對碼。')
    .parse();

const assetName = assetNames[`${process.platform}-${process.arch}`];
if (!assetName) throw new Error(`不支援此系統（${process.platform} ${process.arch}），僅支援 Linux x64、Linux ARM64 和 Windows x64。`);
assertInteractive('請在終端機中執行');

await installClient(assetName);
if (await configPath.exists()) {
    const action = await resolveValue({
        choices: [
            'keep',
            'change',
            'show-code',
            'pair-again',
        ],
        default: 'keep',
        message: '裝置已設定過，請選擇操作：keep 不變、change 修改設定、show-code 顯示配對碼、pair-again 重新配對',
    });

    if (action === 'change') await changeSettings();
    else if (action === 'pair-again') {
        const confirmed = await confirm({
            default: false,
            message: '重新配對會清除所有設定，並與原有裝置中斷同步，確定繼續？',
        });

        if (confirmed) await pair();
    } else if (action === 'show-code') {
        logger.warn('持有配對碼即可讀取和傳送剪貼簿內容，請勿外流：');
        await runInherited`${executablePath.value} pairing-code`;
    }
} else await pair();

if (isWindows) await offerShortcut();
// Quoted, because Git Bash drops the backslashes of a Windows path.
logger.success(`執行以下程式即可開始同步，若已在執行請重新啟動："${executablePath.value}"`);

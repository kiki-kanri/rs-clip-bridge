// Usage: scripts/kit/run.sh scripts/setup-client.ts

import { userInfo } from 'node:os';

import { Command } from '@commander-js/extra-typings';
import { select } from '@inquirer/prompts';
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
import { objectKeys } from 'ts-extras';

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
    const toUrl = (value: string) => value.trim().replace(/^(?!\w+:\/\/)/, 'wss://').replace(/^https:/, 'wss:');
    return toUrl(await resolveValue({
        default: defaultUrl,
        message: '伺服器網址，例如 clip.example.com（沒有 HTTPS 時請加上 ws://）',
        validate: (value) => /^wss?:\/\/[^\s/?#]+\/?$/.test(toUrl(value)) && URL.canParse(toUrl(value)) ? undefined : '網址不正確，請輸入 clip.example.com 或 ws://192.168.1.5:8000 這樣的網址，不含路徑。',
    }));
}

async function changeSettings() {
    const config = JSON.parse(await configPath.readFile('utf8')) as Config;
    while (true) {
        const maxMebibytes = Math.ceil(config.max_content_bytes / mebibyte);
        const setting = await choose(
            '選擇要修改的設定',
            {
                'save': '儲存並結束',
                'discard': '放棄變更',
                'server-url': `伺服器網址：${config.pairing.server_url}`,
                'auth-key': '伺服器的驗證金鑰',
                'max-size': `單次同步的大小上限：${maxMebibytes} MiB`,
                'sync-secrets': `同步從密碼管理器複製的密碼：${config.sync_secrets ? '開啟' : '關閉'}`,
            },
        );

        if (setting === 'discard') return;
        if (setting === 'save') break;
        if (setting === 'server-url') config.pairing.server_url = await askServerUrl(config.pairing.server_url);
        else if (setting === 'auth-key') {
            const authKey = await resolveValue({
                message: '貼上新的驗證金鑰（不會顯示，留空表示不變）',
                required: false,
                secret: true,
            });

            config.pairing.auth_key = authKey?.trim() || config.pairing.auth_key;
        } else if (setting === 'max-size') {
            config.max_content_bytes = mebibyte * Number(await resolveValue({
                default: String(maxMebibytes),
                message: '單次同步的大小上限（MiB）',
                validate: (value) => /^[1-9]\d{0,4}$/.test(value) ? undefined : '請輸入 1 到 99999 的整數。',
            }));
        } else config.sync_secrets = !config.sync_secrets;
    }

    await configPath.replaceFile(JSON.stringify(config, null, 2));
}

async function choose<T extends string>(message: string, choices: Record<T, string>) {
    return await select({
        choices: (objectKeys(choices) as T[]).map((value) => ({
            name: choices[value],
            value,
        })),
        message,
        theme: { style: { keysHelpTip: () => '↑↓ 移動，Enter 確認' } },
    });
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
    const method = await choose(
        '這是第一台裝置嗎？',
        {
            create: '是，建立新的同步群組',
            join: '否，用配對碼加入現有的同步群組',
        },
    );

    const args = method === 'create'
        ? [
            'create',
            await askServerUrl(),
        ]
        : ['join'];

    const secret = await resolveValue({
        message: method === 'create' ? '貼上伺服器的驗證金鑰（不會顯示）' : '貼上配對碼（不會顯示）',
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
    if (method === 'create' && await confirm({ message: '顯示配對碼，用來加入其他裝置？' })) await showPairingCode();
}

async function runPowershell(command: string, env: Record<string, string> = {}) {
    return await runParsed({ env })`powershell.exe -NoProfile -NonInteractive -Command ${command}`;
}

async function showPairingCode() {
    logger.info('在其他裝置執行此安裝程式，選擇用配對碼加入，再貼上以下配對碼。');
    logger.warn('持有配對碼即可讀取和傳送剪貼簿內容，請勿外流：');
    await runInherited`${executablePath.value} pairing-code`;
}

new Command()
    .description('為目前的使用者安裝並設定剪貼簿同步程式。重新執行可更新程式、修改設定或顯示配對碼。')
    .parse();

const assetName = assetNames[`${process.platform}-${process.arch}`];
if (!assetName) throw new Error(`不支援此系統（${process.platform} ${process.arch}），僅支援 Linux x64、Linux ARM64 和 Windows x64。`);
assertInteractive('請在終端機中執行');

await installClient(assetName);
if (await configPath.exists()) {
    const action = await choose(
        '裝置已設定過，選擇操作',
        {
            'keep': '不變更',
            'change': '修改設定',
            'show-code': '顯示配對碼，用來加入其他裝置',
            'pair-again': '重新配對',
        },
    );

    if (action === 'change') await changeSettings();
    else if (action === 'show-code') await showPairingCode();
    else if (action === 'pair-again') {
        const answer = await choose(
            '重新配對會清除所有設定，並與原有裝置中斷同步',
            {
                cancel: '取消',
                pair: '清除並重新配對',
            },
        );

        if (answer === 'pair') await pair();
    }
} else await pair();

if (isWindows) await offerShortcut();
// Quoted, because Git Bash drops the backslashes of a Windows path.
logger.success(`執行以下程式即可開始同步，若已在執行請重新啟動："${executablePath.value}"`);

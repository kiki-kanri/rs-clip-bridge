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
        message: 'Server URL, such as wss://clip.example.com',
        validate: (value) => /^wss?:\/\/[^\s/?#]+\/?$/.test(value) && URL.canParse(value) ? undefined : 'A valid URL that starts with ws:// or wss://, without a path.',
    });
}

async function changeSettings() {
    const config = JSON.parse(await configPath.readFile('utf8')) as Config;
    config.pairing.server_url = await askServerUrl(config.pairing.server_url);
    const authKey = await resolveValue({
        message: 'Auth key of the server (empty keeps the current one)',
        required: false,
        secret: true,
    });

    config.pairing.auth_key = authKey?.trim() || config.pairing.auth_key;

    config.max_content_bytes = Number(await resolveValue({
        default: String(Math.ceil(config.max_content_bytes / mebibyte)),
        message: 'Largest content to send or receive, in MiB',
        validate: (value) => /^[1-9]\d{0,4}$/.test(value) ? undefined : 'A whole number from 1 to 99999.',
    })) * mebibyte;

    config.sync_secrets = await confirm({
        default: config.sync_secrets,
        message: 'Also send what a password manager marks as secret?',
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
        logger.info('The client is up to date.');
        return;
    }

    logger.info('Downloading the client...');
    const data = await downloadGithubReleaseAsset(release, assetName);
    await executablePath.parent.makeDirectory(0o755);
    try {
        await executablePath.replaceFile(data, 0o755);
    } catch (error) {
        // Windows does not replace the file of a running program.
        if (isWindows && installed) throw new Error(`Failed to replace ${executablePath.value}; close the client and rerun.`, { cause: error });
        throw error;
    }

    logger.success(`Installed ${executablePath.value}.`);
}

async function offerShortcut() {
    // The desktop may be redirected, such as to OneDrive.
    const { stdout: desktopDir } = await runPowershell('[Console]::OutputEncoding = [Text.Encoding]::UTF8; [Environment]::GetFolderPath(\'Desktop\')');
    const shortcut = new Path(desktopDir, 'rs-clip-bridge.lnk');
    if (await shortcut.exists() || !await confirm({ message: 'Create a desktop shortcut?' })) return;

    // Without `pause`, the window would close at once and take an error with it.
    await runPowershell(
        `$shortcut = (New-Object -ComObject WScript.Shell).CreateShortcut($env:SHORTCUT); $shortcut.TargetPath = $env:ComSpec; $shortcut.Arguments = '/c ""' + $env:EXECUTABLE + '" || pause"'; $shortcut.Save()`,
        {
            EXECUTABLE: executablePath.value,
            SHORTCUT: shortcut.value,
        },
    );

    logger.success(`Created ${shortcut.value}.`);
}

async function pair() {
    const method = await resolveValue({
        choices: [
            'create',
            'join',
        ],
        message: 'Create a new group of devices, or join one with its pairing code',
    });

    const args = method === 'create'
        ? [
            'create',
            await askServerUrl(),
        ]
        : ['join'];

    const secret = await resolveValue({
        message: method === 'create' ? 'Auth key of the server' : 'Pairing code',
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
        throw new Error(`Failed to set up this device: ${stderr || shortMessage}`);
    }

    // One left by an interrupted run may hold the only copy of its sync key.
    if (hasConfig) await backupPath.remove();
    logger.success('This device is set up.');
    if (method === 'create') logger.info('To add another device, rerun this and choose show-code, then run this on that device and choose join.');
}

async function runPowershell(command: string, env: Record<string, string> = {}) {
    return await runParsed({ env })`powershell.exe -NoProfile -NonInteractive -Command ${command}`;
}

new Command()
    .description('Installs the latest client for the current user, or updates it, and sets it up. Rerun it to update the client, to change its settings or to show the pairing code.')
    .parse();

const assetName = assetNames[`${process.platform}-${process.arch}`];
if (!assetName) throw new Error(`There is no client for ${process.platform} on ${process.arch}; use Linux on x64 or ARM64, or Windows on x64.`);
assertInteractive('run it from an interactive shell to answer its questions');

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
        message: 'This device is already set up; what to do with its settings',
    });

    if (action === 'change') await changeSettings();
    else if (action === 'pair-again') {
        const confirmed = await confirm({
            default: false,
            message: 'Replace every setting, including the sync key? This device leaves its current group.',
        });

        if (confirmed) await pair();
    } else if (action === 'show-code') {
        logger.warn('Whoever has this code can read and send clipboard contents:');
        await runInherited`${executablePath.value} pairing-code`;
    }
} else await pair();

if (isWindows) await offerShortcut();
// Quoted, because Git Bash drops the backslashes of a Windows path.
logger.success(`Start the client, or restart it if it is running: "${executablePath.value}"`);

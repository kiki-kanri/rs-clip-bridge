// Usage: scripts/kit/run.sh scripts/build-client.ts [target...]

import {
    Argument,
    Command,
} from '@commander-js/extra-typings';
import * as kitPaths from '@kikiutils/scripts-kit/constants/paths';
import {
    run,
    runInherited,
    runParsed,
} from '@kikiutils/scripts-kit/exec';
import { logger } from '@kikiutils/scripts-kit/logger';
import { requireCommand } from '@kikiutils/scripts-kit/system';
import { Path } from '@kikiutils/shared/classes/path';
import { cryptoSha256 } from '@kikiutils/shared/crypto-hash';

import { windowsMsvcTarget } from './constants/windows-msvc';
import { prepareWindowsMsvcEnv } from './libs/windows-msvc';

// Static musl: one file runs on any distribution, whatever its libc.
const linuxTargets = [
    'aarch64-unknown-linux-musl',
    'x86_64-unknown-linux-musl',
];

const windowsTargets = [
    'aarch64-pc-windows-msvc',
    windowsMsvcTarget,
];

const supportedTargets = process.platform === 'win32'
    ? windowsTargets
    : [
        ...linuxTargets,
        ...windowsTargets,
    ];

const crate = 'rs-clip-bridge-client';
const distDir = kitPaths.projectDir.join('dist');
const rootDir = kitPaths.projectDir.value;

const [selectedTargets] = new Command()
    .description('Builds the release executables of the client, on Linux for every target and on Windows for the Windows ones, and replaces dist/ with them and their SHA256SUMS.')
    .addArgument(new Argument('[targets...]', 'targets to build').choices(supportedTargets).default(supportedTargets, 'all of them'))
    .parse()
    .processedArgs;

const targets = [...new Set(selectedTargets)].toSorted();
const selectedLinuxTargets = targets.filter((target) => linuxTargets.includes(target));
const selectedWindowsTargets = targets.filter((target) => windowsTargets.includes(target));

async function buildTargets(targets: string[], buildArgs: string[], env: NodeJS.ProcessEnv = process.env) {
    const targetArgs = targets.flatMap((target) => [
        '--target',
        target,
    ]);

    logger.info(`Building for ${targets.join(', ')}...`);
    await runInherited({
        cwd: rootDir,
        env,
    })`cargo ${buildArgs} --release --locked -p ${crate} ${targetArgs}`;
}

async function collectExecutables() {
    const { stdout } = await runParsed({ cwd: rootDir })`cargo metadata --no-deps --format-version 1`;
    const { target_directory: targetDir } = JSON.parse(stdout) as { target_directory: string };
    // Whole, so that no executable of an earlier version stays next to the new ones.
    await distDir.remove();
    await distDir.makeDirectory(0o755);
    const checksums: string[] = [];
    for (const target of targets) {
        const extension = windowsTargets.includes(target) ? '.exe' : '';
        const name = `${crate}-${target}${extension}`;
        const executable = await new Path(targetDir).join(target, 'release', `${crate}${extension}`).readFile();
        await distDir.join(name).replaceFile(executable, 0o755);
        checksums.push(`${cryptoSha256(executable)}  ${name}\n`);
    }

    await distDir.join('SHA256SUMS').replaceFile(checksums.join(''), 0o644);
}

requireCommand('rustup', 'install Rust with rustup (https://rustup.rs) first');
if (selectedLinuxTargets.length) {
    requireCommand('cargo-zigbuild', 'install it with "cargo install --locked cargo-zigbuild"');
    requireCommand('zig', 'install Zig (https://ziglang.org/download), which cargo-zigbuild links with');
}

const isCrossBuildingWindows = selectedWindowsTargets.length > 0 && process.platform !== 'win32';
const windowsEnv = isCrossBuildingWindows ? await prepareWindowsMsvcEnv() : process.env;

// From the repository root, for the toolchain in rust-toolchain.toml.
await run({ cwd: rootDir })`rustup target add ${targets}`;
if (selectedLinuxTargets.length) await buildTargets(selectedLinuxTargets, ['zigbuild']);
if (selectedWindowsTargets.length) {
    await buildTargets(
        selectedWindowsTargets,
        isCrossBuildingWindows
            ? [
                'xwin',
                'build',
            ]
            : ['build'],
        windowsEnv,
    );
}

await collectExecutables();
logger.success(`Built ${targets.length} executables in ${distDir.value}.`);

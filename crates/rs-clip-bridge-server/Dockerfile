# Build stages

## Runs on the architecture of the build machine and cross-compiles, because compiling under emulation takes many times longer
FROM --platform=${BUILDPLATFORM} rust:slim-trixie AS build-base

## Upgrade system packages
RUN apt-get update && \
    apt-get upgrade -y && \
    apt-get install -y --no-install-recommends gcc-aarch64-linux-gnu gcc-x86-64-linux-gnu git libc6-dev-amd64-cross libc6-dev-arm64-cross make mold

## Configure the build environment and working directory
ENV CARGO_TARGET_AARCH64_UNKNOWN_LINUX_GNU_LINKER='aarch64-linux-gnu-gcc' \
    CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_LINKER='x86_64-linux-gnu-gcc'

WORKDIR /app

## Pre-install toolchain using rust-toolchain.toml
COPY ./rust-toolchain.toml ./
RUN rustup toolchain install && \
    rustup target add aarch64-unknown-linux-gnu x86_64-unknown-linux-gnu

## Copy Cargo configuration and dependency manifests for caching
COPY ./.cargo ./.cargo
COPY ./Cargo.lock ./Cargo.toml ./
COPY ./crates/rs-clip-bridge-client/Cargo.toml ./crates/rs-clip-bridge-client/
COPY ./crates/rs-clip-bridge-server/Cargo.toml ./crates/rs-clip-bridge-server/

## Select the Rust target for each image architecture
FROM build-base AS build-amd64
ENV CARGO_BUILD_TARGET='x86_64-unknown-linux-gnu'

FROM build-base AS build-arm64
ENV CARGO_BUILD_TARGET='aarch64-unknown-linux-gnu'

FROM build-${TARGETARCH} AS build-stage

## Prebuild a dummy project to populate the compiled dependency cache
## The workspace does not load without the sources of the client
## The locked cache also makes the architectures take turns, because Cargo fails when both unpack crates into one registry
RUN --mount=type=cache,id=rs-clip-bridge-server-cargo-git,target=/usr/local/cargo/git \
    --mount=type=cache,id=rs-clip-bridge-server-cargo-registry,target=/usr/local/cargo/registry \
    --mount=type=cache,id=rs-clip-bridge-server-target,sharing=locked,target=/cargo-target \
    mkdir ./crates/rs-clip-bridge-client/src ./crates/rs-clip-bridge-server/src && \
    echo 'fn main() {}' >./crates/rs-clip-bridge-client/src/main.rs && \
    echo 'fn main() {}' >./crates/rs-clip-bridge-server/src/main.rs && \
    CARGO_TARGET_DIR=/cargo-target cargo b -r -p rs-clip-bridge-server --all-features --locked && \
    rm -rf ./crates/rs-clip-bridge-server/src

## Copy application sources
COPY ./crates/rs-clip-bridge-server/src ./crates/rs-clip-bridge-server/src

## Build the application
RUN --mount=type=cache,id=rs-clip-bridge-server-cargo-git,target=/usr/local/cargo/git \
    --mount=type=cache,id=rs-clip-bridge-server-cargo-registry,target=/usr/local/cargo/registry \
    --mount=type=cache,id=rs-clip-bridge-server-target,sharing=locked,target=/cargo-target \
    touch ./crates/rs-clip-bridge-server/src/main.rs && \
    CARGO_TARGET_DIR=/cargo-target cargo b -r -p rs-clip-bridge-server --all-features --locked && \
    cp -p "/cargo-target/${CARGO_BUILD_TARGET}/release/rs-clip-bridge-server" ./rs-clip-bridge-server

# Runtime stage
FROM debian:trixie-slim

## Labels
LABEL org.opencontainers.image.title='rs-clip-bridge-server' \
    org.opencontainers.image.description='Relay server for rs-clip-bridge that forwards end-to-end encrypted clipboard data between devices in the same room.' \
    org.opencontainers.image.source='https://github.com/kiki-kanri/rs-clip-bridge' \
    org.opencontainers.image.licenses='MIT'

## Configure working directory
WORKDIR /app

## Install runtime packages and configure the runtime user
RUN \
    ### Upgrade system packages and install runtime dependencies
    apt-get update && \
    apt-get upgrade -y && \
    apt-get install -y --no-install-recommends tini && \
    ### Clean package manager metadata
    apt-get autoremove -y --purge && \
    apt-get clean && \
    rm -rf /var/cache/apt/* /var/lib/apt/lists/* && \
    ### Create the runtime user and set application ownership
    useradd -mr -g nogroup -s /usr/sbin/nologin -u 10001 user && \
    chown 10001:nogroup /app -R

## Copy and configure the entrypoint
COPY --chmod=700 --chown=10001:nogroup ./crates/rs-clip-bridge-server/docker-entrypoint.sh ./
USER 10001
ENTRYPOINT ["tini", "--"]
CMD ["./docker-entrypoint.sh"]

## Configure remaining runtime defaults
## A blob can be larger than its content, so the limit leaves room above the 100 MiB that clients allow by default
ENV RS_CLIP_BRIDGE_BLOB_DIR='/tmp' \
    RS_CLIP_BRIDGE_BLOB_MAX_BYTES=134217728 \
    RS_CLIP_BRIDGE_BLOB_MAX_TOTAL_BYTES=1073741824 \
    RS_CLIP_BRIDGE_HOST='0.0.0.0' \
    RS_CLIP_BRIDGE_PORT=8080

## Copy the application output
COPY --chown=10001:nogroup --from=build-stage /app/rs-clip-bridge-server ./

# SwytchDrive CLI container: for headless boxes (servers, demo VMs). No GUI inside.
# Build:  docker build -t swytchdrive .
# Run:    docker run --rm -it -v swytchdrive:/data -e SWYTCHDRIVE_PASSPHRASE swytchdrive --help
# Base images are the official Docker images from the ECR Public mirror (no Docker Hub sign-in or
# rate limit), pinned by tag; CI rescans the built image with Trivy on every push and nightly.

# 1. Fetch the Swytchcode CLI for the target arch and check it against the sha512 in the script.
FROM public.ecr.aws/docker/library/node:24-trixie-slim AS swy
ARG TARGETARCH
WORKDIR /src
COPY scripts/fetch-swy.mjs scripts/fetch-swy.mjs
RUN case "$TARGETARCH" in \
      amd64) plat=linux-x64 ;; arm64) plat=linux-arm64 ;; \
      *) echo "unsupported arch $TARGETARCH" >&2; exit 1 ;; \
    esac \
 && node scripts/fetch-swy.mjs "$plat" \
 && mv app/src-tauri/binaries/swy-* /swy

# 2. Build only the CLI crate, from the locked dependency set.
FROM public.ecr.aws/docker/library/rust:1-slim-trixie AS build
RUN apt-get update \
 && apt-get install -y --no-install-recommends pkg-config libdbus-1-dev \
 && rm -rf /var/lib/apt/lists/*
WORKDIR /src
COPY . .
RUN cargo build --release --locked -p swytchdrive \
 && cp target/release/swytchdrive /swytchdrive

# 3. Small runtime: our binary, the verified swy, CA roots, libdbus. Runs as a non-root user.
FROM public.ecr.aws/docker/library/debian:trixie-slim
# upgrade: pick up Debian security fixes released after the base image was built.
RUN apt-get update \
 && apt-get upgrade -y --no-install-recommends \
 && apt-get install -y --no-install-recommends ca-certificates libdbus-1-3 \
 && rm -rf /var/lib/apt/lists/* \
 && useradd --uid 10001 --create-home --home-dir /data --shell /usr/sbin/nologin swytch
COPY --from=build /swytchdrive /usr/local/bin/swytchdrive
COPY --from=swy /swy /usr/local/bin/swy
# HOME=/data keeps Swytchcode's credentials.db and our job state on the one mounted volume.
ENV HOME=/data SWYTCHDRIVE_HOME=/data/swytchdrive SWYTCHDRIVE_SWY=/usr/local/bin/swy
USER 10001:10001
WORKDIR /data
VOLUME ["/data"]
ENTRYPOINT ["swytchdrive"]
CMD ["--help"]

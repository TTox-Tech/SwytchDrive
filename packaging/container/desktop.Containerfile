# SwytchDrive desktop image: the app window, served over VNC, for a server you reach by SSH.
# The CLI is inside too. Guide: docs/DEPLOY-VM.md ("Desktop window from the server").
#
# Build:  podman build -f packaging/container/desktop.Containerfile -t swytchdrive-desktop .
# Run:    podman run -d --name swytchdrive-desktop -p 127.0.0.1:5901:5901 \
#           -v swytchdrive:/data -e SWYTCHDRIVE_PASSPHRASE swytchdrive-desktop
#
# Ubuntu base: it ships WebKitGTK 4.1 and TigerVNC from its own archive, so no third-party
# apt repository is trusted (apt checks the archive's signatures). Behind a proxy that only
# passes HTTPS and inspects TLS, pass its CA as a build secret (--secret id=ca,src=/path/ca.pem):
# apt then uses HTTPS with that CA. Without one, nothing changes.

# 1. Swytchcode CLI for the target arch, checked against npm's sha512 (same as the CLI image).
FROM public.ecr.aws/docker/library/node:24-trixie-slim AS swy
ARG TARGETARCH
WORKDIR /src
COPY scripts/fetch-swy.mjs scripts/fetch-swy.mjs
RUN --mount=type=secret,id=ca,required=false,mode=0444 \
    case "$TARGETARCH" in \
      amd64) plat=linux-x64 ;; arm64) plat=linux-arm64 ;; \
      *) echo "unsupported arch $TARGETARCH" >&2; exit 1 ;; \
    esac \
 && if [ -f /run/secrets/ca ]; then export NODE_EXTRA_CA_CERTS=/run/secrets/ca; fi \
 && NODE_USE_ENV_PROXY=1 node scripts/fetch-swy.mjs "$plat" \
 && mv app/src-tauri/binaries/swy-* /swy

# 2. Build the app and the CLI from the locked dependency set.
FROM public.ecr.aws/docker/library/ubuntu:26.04 AS build
ARG TARGETARCH
RUN --mount=type=secret,id=ca,required=false,mode=0444 \
    if [ -f /run/secrets/ca ]; then \
      echo 'Acquire::https::CaInfo "/run/secrets/ca";' > /etc/apt/apt.conf.d/99ca; \
      sed -i 's|http://|https://|g' /etc/apt/sources.list.d/ubuntu.sources; \
    fi \
 && apt-get update \
 && apt-get install -y --no-install-recommends ca-certificates curl build-essential pkg-config \
      libwebkit2gtk-4.1-dev libgtk-3-dev librsvg2-dev libxdo-dev libssl-dev libdbus-1-dev \
 && rm -rf /var/lib/apt/lists/* /etc/apt/apt.conf.d/99ca
# rustup-init, checked against the sha256 the Rust project publishes beside it.
RUN --mount=type=secret,id=ca,required=false,mode=0444 \
    case "$TARGETARCH" in \
      amd64) t=x86_64-unknown-linux-gnu ;; arm64) t=aarch64-unknown-linux-gnu ;; \
      *) echo "unsupported arch $TARGETARCH" >&2; exit 1 ;; \
    esac \
 && ca=""; if [ -f /run/secrets/ca ]; then ca="--cacert /run/secrets/ca"; fi \
 && u="https://static.rust-lang.org/rustup/dist/$t/rustup-init" \
 && curl -fsSL $ca --proto '=https' --tlsv1.2 -o /tmp/rustup-init "$u" \
 && echo "$(curl -fsSL $ca --proto '=https' --tlsv1.2 "$u.sha256" | cut -d' ' -f1)  /tmp/rustup-init" | sha256sum -c - \
 && chmod +x /tmp/rustup-init \
 && /tmp/rustup-init -y -q --profile minimal --default-toolchain stable \
 && rm /tmp/rustup-init \
 && echo "$t" > /triple
ENV PATH=/root/.cargo/bin:$PATH
WORKDIR /src
COPY . .
COPY --from=swy /swy /tmp/swy
RUN --mount=type=secret,id=ca,required=false,mode=0444 \
    if [ -f /run/secrets/ca ]; then export CARGO_HTTP_CAINFO=/run/secrets/ca; fi \
 && mkdir -p app/src-tauri/binaries \
 && cp /tmp/swy "app/src-tauri/binaries/swy-$(cat /triple)" \
 && cargo build --release --locked -p swytchdrive -p swytchdrive-app \
 && cp target/release/swytchdrive target/release/swytchdrive-app /

# 3. Runtime: the app, the CLI, swy, WebKitGTK and a VNC server. Runs as a non-root user.
FROM public.ecr.aws/docker/library/ubuntu:26.04
# /usr/bin/pebble is an unused Go service manager from the base image with its own Go stdlib CVEs.
RUN --mount=type=secret,id=ca,required=false,mode=0444 \
    if [ -f /run/secrets/ca ]; then \
      echo 'Acquire::https::CaInfo "/run/secrets/ca";' > /etc/apt/apt.conf.d/99ca; \
      sed -i 's|http://|https://|g' /etc/apt/sources.list.d/ubuntu.sources; \
    fi \
 && apt-get update \
 && apt-get upgrade -y --no-install-recommends \
 && apt-get install -y --no-install-recommends ca-certificates libwebkit2gtk-4.1-0 libgtk-3-0t64 \
      libxdo3 libdbus-1-3 dbus dbus-x11 tigervnc-standalone-server tigervnc-tools fonts-dejavu-core \
 && rm -rf /var/lib/apt/lists/* /etc/apt/apt.conf.d/99ca \
 && rm -f /usr/bin/pebble \
 && useradd --uid 10001 --create-home --home-dir /data --shell /usr/sbin/nologin swytch
COPY --from=build /swytchdrive /swytchdrive-app /usr/local/bin/
COPY --from=swy /swy /usr/local/bin/swy
COPY packaging/container/desktop-start.sh /usr/local/bin/swytchdrive-desktop
# HOME=/data keeps Swytchcode's credentials.db, our job state and the VNC password on one volume.
# WebKit's own bubblewrap sandbox cannot start inside an unprivileged container; the container
# is the sandbox here, and the page it renders is only SwytchDrive's bundled UI.
ENV HOME=/data SWYTCHDRIVE_HOME=/data/swytchdrive SWYTCHDRIVE_SWY=/usr/local/bin/swy \
    DISPLAY=:1 WEBKIT_DISABLE_SANDBOX_THIS_IS_DANGEROUS=1 WEBKIT_DISABLE_COMPOSITING_MODE=1 \
    LIBGL_ALWAYS_SOFTWARE=1
USER 10001:10001
WORKDIR /data
VOLUME ["/data"]
EXPOSE 5901
ENTRYPOINT ["swytchdrive-desktop"]

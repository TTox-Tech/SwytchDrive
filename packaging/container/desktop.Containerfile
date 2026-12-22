# SwytchDrive desktop image: the app window, served over VNC, for a server you reach by SSH.
# The CLI and a pinned Hermes are inside too. Guide: docs/DEPLOY-VM.md ("Desktop window from the server").
#
# Build:  podman build -f packaging/container/desktop.Containerfile -t swytchdrive-desktop .
# Run:    podman run -d --name swytchdrive-desktop -p 127.0.0.1:5901:5901 -p 127.0.0.1:6080:6080 \
#           -v swytchdrive:/data --secret swytchdrive-passphrase,uid=10001,mode=0400 \
#           -e SWYTCHDRIVE_PASSPHRASE_FILE=/run/secrets/swytchdrive-passphrase swytchdrive-desktop
#
# Ubuntu base: it ships WebKitGTK 4.1 and TigerVNC from its own archive, so no third-party
# apt repository is trusted (apt checks the archive's signatures). Behind a proxy that only
# passes HTTPS and inspects TLS, pass its CA as a build secret (--secret id=ca,src=/path/ca.pem):
# apt then uses HTTPS with that CA. Without one, nothing changes.

# 1. Swytchcode CLI for the target arch, checked against the sha512 in the script (same as the CLI image).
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
# rustup-init of one version, checked against the sha256 kept here.
RUN --mount=type=secret,id=ca,required=false,mode=0444 \
    case "$TARGETARCH" in \
      amd64) t=x86_64-unknown-linux-gnu; sum=dd881cd289f588cae10e098b675fe77e2dc66cba7246a2ef2381f33a0f363c13 ;; \
      arm64) t=aarch64-unknown-linux-gnu; sum=62688ed6e38d7331725d3d7d6029811188350be85d74f07f6edf22929a8a9125 ;; \
      *) echo "unsupported arch $TARGETARCH" >&2; exit 1 ;; \
    esac \
 && ca=""; if [ -f /run/secrets/ca ]; then ca="--cacert /run/secrets/ca"; fi \
 && curl -fsSL $ca --proto '=https' --tlsv1.2 -o /tmp/rustup-init "https://static.rust-lang.org/rustup/archive/1.29.4/$t/rustup-init" \
 && echo "$sum  /tmp/rustup-init" | sha256sum -c - \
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

# 3. Hermes (Nous Research), pinned to a release commit (the tag must point at it), so Agentic mode works inside the image.
# uv is checked against the sha256 Hermes' own installer pins; Python is uv-managed and every
# package is installed hash-checked with --no-deps. Hermes itself is an editable install from the
# checkout, as Hermes requires. UV_NO_CONFIG keeps uv from reading any pyproject while it installs.
# Same base as the runtime stage, so the paths and libraries match when copied.
# packaging/container/hermes/requirements.txt pins Hermes' runtime dependencies with hashes and
# security overrides (see the README there). Upstream's pyproject is checked by sha256 first.
FROM public.ecr.aws/docker/library/ubuntu:26.04 AS hermes
ARG TARGETARCH
ARG HERMES_TAG=v2026.9.24
ARG HERMES_COMMIT=f97608f178d1ffeca59860195ab7da295f7c8e5f
ARG UV_VERSION=0.13.5
ARG HERMES_PYPROJECT_SHA256=6f969b9fdff95e7269ec808361e3ae8be5357036e6257e53a3306878cf8c41dd
COPY packaging/container/hermes/requirements.txt /tmp/hermes-requirements.txt
RUN --mount=type=secret,id=ca,required=false,mode=0444 \
    if [ -f /run/secrets/ca ]; then \
      echo 'Acquire::https::CaInfo "/run/secrets/ca";' > /etc/apt/apt.conf.d/99ca; \
      sed -i 's|http://|https://|g' /etc/apt/sources.list.d/ubuntu.sources; \
    fi \
 && apt-get update \
 && apt-get install -y --no-install-recommends ca-certificates curl git \
 && rm -rf /var/lib/apt/lists/* /etc/apt/apt.conf.d/99ca
RUN --mount=type=secret,id=ca,required=false,mode=0444 \
    case "$TARGETARCH" in \
      amd64) t=x86_64-unknown-linux-gnu; sum=f68d291c75783122dad58ab77def0e13f3233f358731db5d6d7e8715603b928f ;; \
      arm64) t=aarch64-unknown-linux-gnu; sum=4bb69cf95ed13f23713bb7bc09f241896ea0c75b7c557e615a20604b82f9c403 ;; \
      *) echo "unsupported arch $TARGETARCH" >&2; exit 1 ;; \
    esac \
 && ca=""; if [ -f /run/secrets/ca ]; then ca="--cacert /run/secrets/ca"; export SSL_CERT_FILE=/run/secrets/ca GIT_SSL_CAINFO=/run/secrets/ca; fi \
 && curl -fsSL $ca --proto '=https' --tlsv1.2 -o /tmp/uv.tgz "https://github.com/astral-sh/uv/releases/download/$UV_VERSION/uv-$t.tar.gz" \
 && echo "$sum  /tmp/uv.tgz" | sha256sum -c - \
 && tar -xzf /tmp/uv.tgz -C /tmp && mv "/tmp/uv-$t/uv" /usr/local/bin/uv && rm -rf /tmp/uv* \
 && git clone -q --depth 1 --branch "$HERMES_TAG" https://github.com/NousResearch/hermes-agent /opt/hermes/src \
 && test "$(git -C /opt/hermes/src rev-parse HEAD)" = "$HERMES_COMMIT" \
 && rm -rf /opt/hermes/src/.git /opt/hermes/src/website /opt/hermes/src/tests /opt/hermes/src/tests-js \
 && echo "$HERMES_PYPROJECT_SHA256  /opt/hermes/src/pyproject.toml" | sha256sum -c - \
 && cd / \
 && export UV_NO_CONFIG=1 UV_PYTHON_INSTALL_DIR=/opt/hermes/python UV_PYTHON_PREFERENCE=only-managed \
    UV_CACHE_DIR=/tmp/uv-cache UV_COMPILE_BYTECODE=1 \
 && uv venv --python 3.13 /opt/hermes/venv \
 && uv pip install --python /opt/hermes/venv/bin/python --require-hashes --no-deps -r /tmp/hermes-requirements.txt \
 && uv pip install --python /opt/hermes/venv/bin/python --no-deps -e /opt/hermes/src \
 && rm -rf /tmp/uv-cache /tmp/hermes-requirements.txt /opt/hermes/python/*/lib/python3.*/ensurepip \
      /opt/hermes/python/*/lib/python3.*/site-packages/pip /opt/hermes/python/*/lib/python3.*/site-packages/pip-*.dist-info \
 && /opt/hermes/venv/bin/hermes --version

# Browser view (port 6080): websockify from PyPI and noVNC's core from npm, both checked by sha256.
# websockify runs on Hermes' uv-managed Python in its own venv, without optional extras: numpy only
# speeds up unmasking browser-to-server frames, and its token plugins (redis, jwcrypto) are unused.
# Ubuntu's novnc package would pull in Node.js, so only noVNC's core library is taken and the page
# is our own (packaging/container/webvnc).
ARG WEBSOCKIFY_VERSION=0.13.0
ARG WEBSOCKIFY_SHA256=ac497a8dafc7f51d28ca989f01cdf5f8add663a497d425a56b159dcb8d6a314c
ARG NOVNC_VERSION=1.7.0
ARG NOVNC_SHA256=32689f18d6abe96bc6530828a6bd0b9ae33bda07c083a6575ed255b5a8f2e903
RUN --mount=type=secret,id=ca,required=false,mode=0444 \
    ca=""; if [ -f /run/secrets/ca ]; then ca="--cacert /run/secrets/ca"; export SSL_CERT_FILE=/run/secrets/ca; fi \
 && export UV_NO_CONFIG=1 UV_PYTHON_INSTALL_DIR=/opt/hermes/python UV_PYTHON_PREFERENCE=only-managed \
    UV_CACHE_DIR=/tmp/uv-cache UV_COMPILE_BYTECODE=1 \
 && uv venv --python 3.13 /opt/webvnc/venv \
 && printf 'websockify==%s --hash=sha256:%s\n' "$WEBSOCKIFY_VERSION" "$WEBSOCKIFY_SHA256" > /tmp/webvnc.txt \
 && uv pip install --python /opt/webvnc/venv/bin/python --require-hashes --no-deps -r /tmp/webvnc.txt \
 && curl -fsSL $ca --proto '=https' --tlsv1.2 -o /tmp/novnc.tgz \
      "https://registry.npmjs.org/@novnc/novnc/-/novnc-$NOVNC_VERSION.tgz" \
 && echo "$NOVNC_SHA256  /tmp/novnc.tgz" | sha256sum -c - \
 && mkdir -p /opt/webvnc/www \
 && tar -xzf /tmp/novnc.tgz -C /opt/webvnc/www --strip-components=1 package/core package/vendor package/LICENSE.txt \
 && rm -rf /tmp/uv-cache /tmp/webvnc.txt /tmp/novnc.tgz \
 && /opt/webvnc/venv/bin/websockify --help >/dev/null

# 4. Runtime: the app, the CLI, swy, Hermes, WebKitGTK, a VNC server and its browser view. Runs as a non-root user.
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
COPY --from=hermes /opt/hermes /opt/hermes
COPY --from=hermes /opt/webvnc /opt/webvnc
COPY packaging/container/webvnc/ /opt/webvnc/www/
COPY packaging/container/session-bus.conf /etc/swytchdrive/session-bus.conf
COPY packaging/container/desktop-start.sh /usr/local/bin/swytchdrive-desktop
# HOME=/data keeps Swytchcode's credentials.db, our job state and the VNC password on one volume.
# WebKit's own bubblewrap sandbox cannot start inside an unprivileged container; the container
# is the sandbox here, and the page it renders is only SwytchDrive's bundled UI. The agent is
# different: the app limits it with Landlock, so it can't open /data or the app's environment.
ENV HOME=/data SWYTCHDRIVE_HOME=/data/swytchdrive SWYTCHDRIVE_SWY=/usr/local/bin/swy \
    DISPLAY=:1 WEBKIT_DISABLE_SANDBOX_THIS_IS_DANGEROUS=1 WEBKIT_DISABLE_COMPOSITING_MODE=1 \
    LIBGL_ALWAYS_SOFTWARE=1 PYTHONDONTWRITEBYTECODE=1
# vm-setup.sh passes the passphrase as a mounted file only to images that say they read it.
LABEL tech.ttox.swytchdrive.passphrase-file=1
USER 10001:10001
WORKDIR /data
VOLUME ["/data"]
EXPOSE 5901 6080
ENTRYPOINT ["swytchdrive-desktop"]

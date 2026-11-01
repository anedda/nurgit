# NurGit in a container (Podman or Docker): nothing to install on the system but the engine.
#   Daily development:  ./scripts/dev.sh   (check, ui, gui, shell...)
#   Linux packages:     ./scripts/build-linux.sh   (tests, then AppImage/.deb/.rpm in ./out)
#
# Ubuntu 22.04 is deliberately "old", as in NurDiff: the binaries compiled here use a glibc
# that is not too recent and so also run on newer distributions. Its own git (2.34) is older than
# the minimum we support, so git 2.43.0 is built from source below: what passes here also passes on
# the oldest Git we declare (the CI also tries the latest one).
# The full image name avoids Podman's registry choice prompt.

FROM docker.io/library/ubuntu:22.04 AS base
ENV DEBIAN_FRONTEND=noninteractive

RUN apt-get update && apt-get install -y --no-install-recommends \
        build-essential curl wget file ca-certificates pkg-config xz-utils patchelf \
        libssl-dev libwebkit2gtk-4.1-dev libxdo-dev \
        libayatana-appindicator3-dev librsvg2-dev \
    && rm -rf /var/lib/apt/lists/*

# Node.js 22
RUN curl -fsSL https://deb.nodesource.com/setup_22.x | bash - \
    && apt-get install -y --no-install-recommends nodejs \
    && rm -rf /var/lib/apt/lists/*

# Rust (stable)
ENV RUSTUP_HOME=/usr/local/rustup \
    CARGO_HOME=/usr/local/cargo \
    PATH=/usr/local/cargo/bin:$PATH
RUN curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y --profile minimal \
    && chmod -R a+rX /usr/local/rustup

# Git 2.43.0, the minimum version supported, from source (the one of Ubuntu 22.04 is too old).
# It goes to /usr/local, with its own copy of the helpers; no other git is installed.
ARG GIT_VERSION=2.43.0
RUN apt-get update && apt-get install -y --no-install-recommends \
        libcurl4-openssl-dev zlib1g-dev libexpat1-dev gettext \
    && curl -fsSL https://mirrors.edge.kernel.org/pub/software/scm/git/git-${GIT_VERSION}.tar.xz | tar -xJ -C /tmp \
    && make -C /tmp/git-${GIT_VERSION} prefix=/usr/local NO_TCLTK=1 NO_PERL=1 NO_PYTHON=1 -j"$(nproc)" install \
    && rm -rf /tmp/git-${GIT_VERSION} /var/lib/apt/lists/* \
    && git --version | grep -q "version ${GIT_VERSION}$"

# git needs an identity to create the commits of the test repositories; the container's home changes at every run.
RUN git config --system user.name "NurGit Test" \
    && git config --system user.email "test@nurgit.invalid" \
    && git config --system --add safe.directory '*'

WORKDIR /src


# --- Tests of the Rust crates (the Tauri crate is not among the default members) ---
FROM base AS test
COPY . .
RUN --mount=type=cache,target=/usr/local/cargo/registry \
    --mount=type=cache,target=/usr/local/cargo/git \
    --mount=type=cache,target=/src/target \
    cargo test


# --- Build of the app (AppImage, .deb, .rpm) ----------------------------------
FROM base AS build
COPY . .
RUN npm ci

# AppImage: there is no FUSE in the container, so its tools are extracted and run directly.
ENV APPIMAGE_EXTRACT_AND_RUN=1 \
    NO_STRIP=true

# The target folder is a build cache (fast on later builds), so the results are copied to /out in the same step.
RUN --mount=type=cache,target=/usr/local/cargo/registry \
    --mount=type=cache,target=/usr/local/cargo/git \
    --mount=type=cache,target=/src/target \
    rm -rf target/release/bundle \
    && npm run tauri build \
    && mkdir -p /out \
    && cp -r target/release/bundle/. /out/ \
    && cp target/release/nurgit /out/nurgit


# --- Daily development: ./scripts/dev.sh ---------------------------------------
# Like `base`, plus clippy/rustfmt and Chromium with Playwright for ./tools/ui-test/run.sh.
# The code is not in the image: ./scripts/dev.sh mounts the repository at /src.
FROM base AS dev
RUN apt-get update && apt-get install -y --no-install-recommends \
        python3 python3-pip python3-pil imagemagick fonts-dejavu-core fonts-liberation libgl1-mesa-dri \
    && rm -rf /var/lib/apt/lists/*
RUN rustup component add clippy rustfmt
# The browsers live outside the home: in the container the user changes at every run.
ENV PLAYWRIGHT_BROWSERS_PATH=/opt/pw-browsers
RUN pip3 install --no-cache-dir playwright \
    && playwright install --with-deps chromium \
    && rm -rf /var/lib/apt/lists/* \
    && chmod -R a+rX /opt/pw-browsers /usr/local/rustup
# Without this, system-ui/sans-serif fall back to DejaVu Sans, much wider than the fonts of a real
# desktop: the screenshots of the UI test would not look like the real thing.
RUN printf '%s\n' '<?xml version="1.0"?>' '<!DOCTYPE fontconfig SYSTEM "fonts.dtd">' '<fontconfig>' \
        '<match target="pattern"><edit name="family" mode="prepend" binding="strong"><string>Liberation Sans</string></edit></match>' \
        '</fontconfig>' > /etc/fonts/conf.d/10-nurgit-sans.conf
# AppImage for `./scripts/dev.sh package`, same as in the build stage.
ENV APPIMAGE_EXTRACT_AND_RUN=1 \
    NO_STRIP=true

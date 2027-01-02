# The container image

One image holds every program of the project, for x86 and ARM machines. This page says what is in
it, how to build it, how to put it into a registry of yours, and how to check what you run.

**No image has been published by this project.** The release workflow has a job for it that has
never run. Every guide here therefore builds the image, and the cloud guides push it to a
registry of your own.

![The build script compiles the programs for both kinds of processor, or takes them from the archives of a release. It puts them into the folder oci, one subfolder for each architecture, and reads each file's header so that an ARM image cannot hold Intel programs. Docker then builds one image for each. Without the push option the image stays on your machine. With it both go to your registry under one name, with a list of contents and a build record.](../../assets/diagrams/image-build.svg)

## Contents

- [What is in it](#what-is-in-it)
- [Build it for this machine](#build-it-for-this-machine)
- [Build it for both architectures](#build-it-for-both-architectures)
- [Put it into a registry](#put-it-into-a-registry)
- [Carry an image to another machine](#carry-an-image-to-another-machine)
- [Choose the program](#choose-the-program)
- [Check an image](#check-an-image)
- [Names and versions](#names-and-versions)
- [Publishing from this repository](#publishing-from-this-repository)
- [Sources and review date](#sources-and-review-date)

## What is in it

| Part | Detail |
|---|---|
| The programs | static Linux programs, in `/`, such as `/tn-opendata-mcp`. All of `servers/`, unless you build fewer |
| Certificates | `/etc/ssl/certs/ca-certificates.crt`, Mozilla's roots as Alpine packages them. The programs need them to check the portals |
| The cache folder | `/var/cache/tn-mcp`, empty, owned by the user of the image. A new volume mounted there gets that owner |
| The notices | the licence, and those of the data and the widget |
| The user | 65532, never root |
| The settings | HTTP on `0.0.0.0:8080`, and a log in JSON |

It is built from nothing (`FROM scratch`), so there is no shell, no package manager and no
`curl`. That is also why it has no Docker health check: let your platform ask `/healthz` and
`/readyz`. It holds no token and will not start without one.

## Build it for this machine

You need Docker with Buildx, [Rust](https://rustup.rs), and on Debian or Ubuntu `build-essential`
and `musl-tools`. From the top of the repository:

```sh
./scripts/build-image.sh --build
```

If Docker needs root on your machine, put `DOCKER="sudo docker"` in front, so that only Docker
runs as root. The last line names the image, by default after the commit:

```text
==> tunisia-open-data-mcp:01b3e33 is in this machine's Docker, for linux/amd64
```

To build faster and smaller, name the programs you want: `--only tn-opendata-mcp`.

## Build it for both architectures

Each program is compiled on your machine for both kinds of processor. Nothing runs in an
emulator. On an x86 machine the ARM programs need two more tools:

```sh
cargo install cargo-zigbuild --version 0.25.1 --locked
pip install ziglang==0.17.1
export CARGO_ZIGBUILD_ZIG_PATH="$(python3 -c 'import ziglang, os; print(os.path.join(os.path.dirname(ziglang.__file__), "zig"))')"
```

Before it packs a program, the script reads the file's header. If a program for x86 is about to
go into the ARM image, the build stops.

The archives of a release work too, and save the compiling:

```sh
./scripts/build-image.sh --archives path/to/the/archives --arch amd64,arm64
```

Keeping two architectures under one name on your own machine needs Docker's containerd image
store, which new installations use. A registry always can.

## Put it into a registry

A registry is a server that keeps images. Cloud Run, Render, Modal and Kubernetes fetch from one.
Any will do. With GitHub's:

1. Make a [personal access token (classic)](https://github.com/settings/tokens) with the scope
   `write:packages`. The newer fine-grained tokens do not work for packages.
2. Sign in. The command reads the token from what you type, so that it is not in the history:

   ```sh
   docker login ghcr.io --username YOUR-GITHUB-NAME
   ```

3. Build and push, with a version you choose:

   ```sh
   ./scripts/build-image.sh --build --arch amd64,arm64 \
     --image ghcr.io/YOUR-GITHUB-NAME/tunisia-open-data-mcp --version 2027-01-02 --push
   ```

4. Read the digest, the image's fingerprint, in what it prints last. The guides use it:

   ```sh
   docker buildx imagetools inspect ghcr.io/YOUR-GITHUB-NAME/tunisia-open-data-mcp:2027-01-02
   ```

A new package at GitHub is private. Either give your platform a token with `read:packages`, or
make the package public in its settings. Public cannot be undone.

With `--push` the image carries an SBOM, which lists what is in it, and a provenance record,
which says how it was built. Read them:

```sh
docker buildx imagetools inspect NAME:VERSION --format '{{ json .SBOM }}'
docker buildx imagetools inspect NAME:VERSION --format '{{ json .Provenance }}'
```

Both are your own statements. They are not signed, so they help you, and prove nothing to others.

## Carry an image to another machine

Without a registry, from a large machine to a small one of the same architecture:

```sh
docker save tunisia-open-data-mcp:01b3e33 | gzip | ssh you@small-machine 'gunzip | sudo docker load'
```

## Choose the program

The image starts `tn-opendata-mcp`. To run another, change the entry point:

```sh
docker run --rm --entrypoint /tn-ins-mcp tunisia-open-data-mcp:01b3e33 --version
```

In Compose the word is `entrypoint`, in Kubernetes and Cloud Run `command`. Documents are read in
a second process that the program starts from its own file, which works in the image as it does
outside.

## Check an image

```sh
sudo python3 scripts/test-image.py tunisia-open-data-mcp:01b3e33
```

It starts containers on this machine and checks:

- each program against its architecture, and its version;
- that the user is not root, no credential is inside, and no safety setting was changed;
- that it refuses to start without a token, with a short one, or in the removed public mode;
- the probes, the tokens, the name check and both protocols;
- that a token added to the file works without a restart;
- an XLS and a PDF file, read in the second process from a small portal the script plays;
- a clean stop, and the cache volume of the statistics server.

For the ARM image on an x86 machine, install `qemu-user-static` and add `--platform linux/arm64`.

### Measure it under several clients

```sh
sudo python3 scripts/test-image.py tunisia-open-data-mcp:01b3e33 --load --memory 512m --cpus 1
```

For 8 seconds each, 1, 4 and 16 clients ask without a pause for the tool list, for an Excel sheet
of 76 KB and for the first pages of a monthly bulletin, a PDF of 683 KB. Each client has a token of
its own. The server keeps a sheet once it has read it and reads a PDF again for every call, so the
PDF is what shows the work of reading.
Measured on 2027-01-02 on one x86_64 machine with 4 processors, which also ran the clients:

| Container | Clients | Tool list, half the answers within | PDF, half within | PDF, 19 of 20 within |
|---|---|---|---|---|
| 2 GB, 2 processors | 1 | 0.003 s | 0.087 s | 0.107 s |
| 2 GB, 2 processors | 4 | 0.003 s | 0.099 s | 0.185 s |
| 2 GB, 2 processors | 16 | 0.003 s | 0.761 s | 0.801 s |
| 512 MB, 1 processor | 1 | 0.003 s | 0.088 s | 0.108 s |
| 512 MB, 1 processor | 4 | 0.003 s | 0.379 s | 0.401 s |
| 512 MB, 1 processor | 16 | 0.003 s | 1.512 s | 1.611 s |

No call failed. The limit per token refused some of them, as it should when a client never pauses.
The container held at most 28 MiB in both cases.

These figures are not a capacity. The documents came from the machine itself, so the wait for a
ministry's site is missing, and the same two documents were asked for again and again. A larger
document needs more memory: a reader may take up to 512 MiB, and two may run at once. Keep the 2 GB,
and measure with your own documents before you lower it.

### Check what you deploy

To check what you are about to deploy, compare the digest that your platform reports with the one
you pushed.

## Names and versions

| Use | For |
|---|---|
| `NAME:2027-01-02`, `NAME:1.9.0`, or the commit | people, to say which one |
| `NAME@sha256:…` | every deployment. A tag can be moved to another image, a digest cannot |
| `latest` | nothing. It says neither what runs nor what to go back to |

## Publishing from this repository

[`release.yml`](../../../.github/workflows/release.yml) has a job named `image`. It would push
`ghcr.io/<owner>/<repository>` for both architectures when a version tag is pushed. The workflow
is switched off, and releases are made by [the local route](../../06-runbooks/release-local.md),
which builds no image. To publish one for a release, a maintainer runs the commands of
[Put it into a registry](#put-it-into-a-registry) on the release's commit, with `--archives` and
the release's own archives, so that the image holds the very files the checksums name.

## Sources and review date

- [Multi-platform builds](https://docs.docker.com/build/building/multi-platform/)
- [Bake](https://docs.docker.com/build/bake/)
- [GitHub's container registry](https://docs.github.com/en/packages/working-with-a-github-packages-registry/working-with-the-container-registry)

Last reviewed on 2027-01-02. On that day both architectures were built and passed the check, the
ARM one under emulation. Nothing was pushed to a registry.

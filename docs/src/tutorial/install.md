# Install Licencify

Licencify is one binary, and the file name is `licencify` on every platform. You can compile it from the Git repository, or you can install that same program with Cargo. After either method, run `licencify --version` and make sure that the command prints a version line.

A build that is not marked as a release writes the schema URL for the `main` branch into new configuration files. A release build writes the schema URL for its `vX.Y.Z` tag, and the compile fails when that tag does not match the package version.

## Install with mise

If you use [mise](https://mise.jdx.dev/), install the `licencify` tool directly with the `packslip` backend:

```bash
mise use packslip:MRDGH2821/Licencify
```

## Build from the repository

Clone the repository and compile the release binary. The executable is `target/release/licencify`. Put that directory on your `PATH`, or call the binary by its path, so the later tutorials can run `licencify` by name.

```bash
git clone https://github.com/MRDGH2821/Licencify
cd Licencify
cargo build --release
```

## Install with Cargo

Cargo can install the same binary from the Git repository. The command places `licencify` in Cargo's bin directory. Make sure that this directory is on your `PATH` before you open a new terminal and run the quick start.

```bash
cargo install --git https://github.com/MRDGH2821/Licencify
```

## Work on the source tree

People who change Licencify use mise to install the pinned Rust toolchain. The repository file `CONTRIBUTING.md` lists that setup and the checks that run before a change. This site does not replace that file, so follow `CONTRIBUTING.md` when you are editing the program itself.

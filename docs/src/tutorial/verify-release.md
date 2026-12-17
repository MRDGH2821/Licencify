# Confirm a GitHub release

Tag releases publish `packslip.sigstore.json` next to the platform binaries and the checksums. Confirm the binary with packslip before you run it. Inspecting the bundle with `packslip show` prints the bundle, and that command does not confirm the binary.

## Install packslip

Install packslip with mise when you do not already have it. The package name is `github:jdx/packslip`. The getting-started guide for that tool is at <https://packslip.dev/docs/getting-started/>.

```bash
mise use -g github:jdx/packslip
```

## Confirm the binary

Download `packslip.sigstore.json` and the binary you intend to run from the same GitHub release. Replace the artifact name in the command when your platform is not `x86_64-unknown-linux-gnu`. The command checks the workflow identity and the signed digest of the file you name.

```bash
packslip verify packslip.sigstore.json \
  --identity-prefix https://github.com/MRDGH2821/Licencify/ \
  --issuer https://token.actions.githubusercontent.com \
  --artifact licencify-x86_64-unknown-linux-gnu
```

Windows GNU, GNU LLVM, ARM hard-float, and NEON binaries are selectable variants. Their default counterparts keep an unqualified artifact name. Download the variant that matches the machine you will run, and pass that file name to `--artifact`.

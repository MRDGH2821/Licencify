# Package manifests

Manifest updates are off unless you pass `licencify init --update-manifest` or set `update-manifest = true`. The command looks at `Cargo.toml`, `package.json`, and `pyproject.toml` in the project directory. A file that is absent is skipped. A file that cannot be parsed is named in the error, and the command exits 1. Manifests that were already written in that run are named in the same error.

Licencify refuses the update when it would have to guess a package licence. That happens when covered files declare more than one licence, or when those files declare a licence that is not the selected one. Pass one SPDX expression yourself in that case. The update can run without writing new licence files, and it will not point a manifest at a notice that does not exist.

## Proprietary notices

A proprietary selection is `proprietary` or `LicenseRef-Proprietary`. The manifest path is the one existing root notice (`LICENCE`, `LICENSE`, or `COPYING`, including the text, HTML, and Markdown names the tool already recognises). When no root notice exists, the path is `LICENSES/LicenseRef-Proprietary.txt`. Several root notices at once stop the update.

Cargo removes `license`, sets `license-file` to that path, and sets `publish = false`. npm sets `private` to `true` and sets `license` to `SEE LICENSE IN <filename>`. It does not write `LicenseRef-Proprietary` into npm's `license` field. Python removes `project.license`, records the notice in `license-files`, and warns that private publication is controlled outside that file.

## Switching back to an SPDX identifier

Choosing an SPDX identifier again writes that identifier into the manifest licence field. Cargo leaves `publish = false` in place and warns you to change it before you publish. npm leaves `private` set to `true` and warns in the same way. Python writes the SPDX identifier and does not add a private-publication flag of its own.

```bash
licencify init --update-manifest --yes
licencify config set update-manifest=true
```

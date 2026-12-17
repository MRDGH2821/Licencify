# Licencify

[![Copier](https://img.shields.io/endpoint?url=https://raw.githubusercontent.com/copier-org/copier/refs/heads/master/img/badge/black-badge.json)](https://github.com/copier-org/copier)

A command-line tool that adds an open-source licence, or a proprietary notice, to a project.

The guide is at <https://mrdgh2821.github.io/Licencify/>.

## Quick start

```bash
licencify init
licencify config set 'licence="MIT"'
licencify config set 'author="Jane Doe"'
licencify config set 'year="2025"'
licencify init --yes
licencify annotate --licence MIT --author "Jane Doe" --year 2025 --yes
licencify check
```

See [CONTRIBUTING.md](./CONTRIBUTING.md) to work on Licencify.

Licencify is released under the [MIT licence](./LICENCE).

# Development

## Dev environment and workflow

All development dependencies and tools are managed using a [Nix flake](https://github.com/bearbearean/nbsp/blob/main/flake.nix) and [Nix shell](https://github.com/bearbearean/nbsp/blob/main/shell.nix). Combined with [direnv](https://direnv.net/) a reproducible development environment can automatically be established in the terminal.

[cargo-make](https://sagiegurari.github.io/cargo-make/) is the main tool used for managing commonly used development tasks. See [Makefile.toml](https://github.com/bearbearean/nbsp/blob/main/Makefile.toml) for all available tasks. [Podman](https://podman.io/) is used to start a PostgreSQL container to use as the development database.

The general development workflow is:

1. Start the database using `makers start-db`
2. Run nbsp in development mode using `makers dev`
3. Make code changes
4. Run the unit and integration tests using `makers test` (optionally `makers test-cov` opens the code coverage report in Firefox)
5. Commit and push to the `dev` branch

## Version release procedure

[A GitHub Actions workflow](https://github.com/bearbearean/nbsp/actions/workflows/release-plz.yml) using [release-plz](https://release-plz.dev) is set up to automatically create [the CHANGELOG.md](https://github.com/bearbearean/nbsp/blob/main/CHANGELOG.md) and [a release PR](https://github.com/bearbearean/nbsp/issues?q=is%3Apr%20chore%3A%20release) whenever new commits are pushed to the `main` branch.

The release PR stays open until we want to release a new version, any changes to `main` will be added in the PR. When we want to release a new version, all we have to do is merge the PR and the actions workflows will take care of the rest.

Release-plz will publish [the nbsp crate](https://crates.io/crates/nbsp) (using trusted publishing) and create [a release on GitHub](https://github.com/bearbearean/nbsp/releases).

Once a new release is created on GitHub [the release binary workflow](https://github.com/bearbearean/nbsp/actions/workflows/release-binary.yml) will then compile the nbsp binary and upload it to the GitHub release.

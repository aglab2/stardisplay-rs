# Releasing

## Publishing a release

1. Set the new `version` in `Cargo.toml`, then update the lockfile and commit:
   ```sh
   cargo update --workspace
   git commit -am "Release 0.2.0"
   ```
2. Push, then wait for Checks to pass on GitHub:
   ```sh
   git push origin master
   ```
3. Tag that commit and push the tag:
   ```sh
   git tag v0.2.0
   git push origin v0.2.0
   ```

It attaches only `stardisplay-windows-x64.exe` and `stardisplay-linux-x64.zip`, which holds `stardisplay`, `stardisplay-elevator` and `install-elevator.sh`. The updater looks for the `.exe`, the `.zip` and the `stardisplay` in it by name, so do not rename them.

Linux users run `./install-elevator.sh` once from the unpacked folder. It copies the elevator to `/usr/local/bin` and gives it `cap_sys_ptrace`, asking for the password through `sudo`.

The updater replaces only `stardisplay`. If a release changes the elevator, tell Linux users to download the zip and run `install-elevator.sh` again.

## Building locally

```sh
cargo build --locked --release -p stardisplay -p stardisplay-elevator
```

The programs land in `target/release`. To make the Linux zip as well:

```sh
zip -j stardisplay-linux-x64.zip target/release/stardisplay target/release/stardisplay-elevator tools/release/install-elevator.sh
```

A local build may need a newer glibc than the CI one, so share the CI build.

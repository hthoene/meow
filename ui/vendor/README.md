`slop2gether-theme` holds the parts of https://github.com/hthoene/slop2gether-theme that the
interface uses. All files are unmodified. `slop2gether-theme.json` lists them and names the commit
they were copied from.

## Updating the theme

| Command                   | What it does                                                                |
| ------------------------- | --------------------------------------------------------------------------- |
| `cargo xtask theme check` | Only lists the used files that differ from the `main` of the theme          |
| `cargo xtask theme`       | Copies them and records the commit. Without a difference, it writes nothing |

The check exits with 0 if no used file changed, with 2 if some did and with another code if it failed.

- To use another file of the theme, add it to `files` and run `cargo xtask theme`. Whatever a listed
  file loads is copied and added to the list by itself.
- If a listed file was removed or renamed in the theme, both commands fail and change nothing. Adapt
  the interface and `files`, then run the command again.

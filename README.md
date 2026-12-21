![prast banner](assets/banner.jpg)

# 🦀 prast

> *You enter a directory. The air smells faintly of `Cargo.toml` and stale build artifacts. Three dark corridors branch off into the fog.*

**prast** (Project AST) is a lazy, torch-lit spelunker for source trees and `.zip` archives.

Instead of blindly reading every file in sight—or unpacking archives onto disk—it peers into tunnel entrances, sniffs manifests, bundles, FFI bridges, vendored relics, and `.git` trails, and maps only as deep as the torchlight warrants. For `.zip` files, it steals the dungeon map straight from the Central Directory and only picks the lock on individual chests when a clue demands it.

## Light a Torch

```sh
cargo run -- /path/to/unknown/territory -i
```

Once inside, ask `?` to see what your torch and pickaxe can do (`dig`, `peek`, `fog`, `open`, `rescan`).

*(Requires a directory or a `.zip`. Tarballs are still sealed behind ancient stone doors.)*

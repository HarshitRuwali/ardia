# Compare two ways of handling pin keys, sequence by sequence

Three stores sync through scratch folders and play random steps: pin, unpin, folders, rename, close, reopen, a second window, and computers going offline. A seed always plays the same steps, so two builds can be compared one by one. `main` against itself shows no difference from normal starts.

```sh
probe/pin-keys/run.sh 0 out/main-0.txt      # on main; 3000 seeds, about 90 s on a CI runner
probe/pin-keys/run.sh 0 out/again-0.txt     # main once more: the noise level
probe/pin-keys/run.sh 0 out/mine-0.txt      # with a change to crates/ardia-sync or crates/ardia-state
cd out && python3 ../probe/pin-keys/compare.py mine -v
```

- `rule.rs`: no two different pins, pages or folders in one profile share a key.
- `compare.rs`: the steps, and what counts as worse: a pin or page gone, a shared key, or more tabs at the end.
- Starts: "same pins on both, never renamed" is where `main` is right. "Old keys swapped" is the start of #17529, where `main` has already lost pins, so more tabs there is expected.

`run.sh` puts its test into `crates/ardia-sync/src` and takes it out again afterwards.

## First test for any answer to the key question

Two sequences where giving a moved folder's tabs new keys (branch `hold/14157-folder-keys` in this fork) was worse than `main`. Both start from swapped keys and gave the same result 10 times out of 10 on each version, on 2026-12-27.

```sh
probe/pin-keys/run.sh replay 34772,35431 moves
```

| Seed | `main` | With new keys for the moved folder |
| --- | --- | --- |
| 34772 | no fault, 15 tabs in all | 19 tabs: one more copy of the Docs page on two computers, two more on the third |
| 35431 | the Docs2 pin stays, other tabs share a key | the Docs2 pin is lost |

Each line prints, separated by tabs: seed, kind of start, pins lost, pages gone, shared keys, most copies of one page, tabs in all, whether it settled, the pages on each computer, first loss, first broken folder, the pins at the start, and the steps. A right answer has no pin lost, no page gone and no shared key in either.

`moves.rs` is the comparison with one more kind of step: pins and pinned folders that move to another profile and back. Compare two builds with it the same way:

```sh
probe/pin-keys/run.sh 10 out/main-10.txt moves
```

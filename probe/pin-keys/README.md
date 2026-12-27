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

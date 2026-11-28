# Evacuation warning and Evacuation Losses against A0, with edited saves

Date: 2026-11-28/29. Tracker item "Blokada i utrata wojsk" (movement), F-021.

## How

The AI never held a blockade over a player system with troops and production
in five A0 sessions (parts 14, 15, 18, 19). So the original's save format was
reverse-engineered (`ghidra/notes/original-save-format.md`) and an enemy fleet
was moved into a player system in a genuine save. The original loads every
edited save. The owner approved edited saves on 2026-11-16 and this approach on
2026-11-28.

Original REBEXE.EXE (sha256 b3fe3997...), Windows 10 VM, QMP screendumps
(640x480). Captures, the edited saves and the tools are in `.artifacts/a0-vm/`
(parts 19, 20, 21 and `2026-11-29-production-halt-22`, each with a README and `SHA256SUMS`); they are not
committed.

## Results

1. **Evacuation warning: matches the port.** Alliance game (STDAWIN2 day 71,
   genuine), the Imperial Star Destroyer of Chandrila moved over the
   Alliance's Drall with the blockade bit. A plain Move of a Wookiee Regiment
   from Drall opens the confirmation with the evacuation picture: "Units
   evacuating from worlds under blockade risk being destroyed by blockading
   vessels. Are you sure you want to proceed with the evacuation? Transit time
   in days / Wookiee Regiment: 20" (b-01, b-02). Confirmed Move shows the same
   (b-03). The port asks the same way (`orders::move_out_of_blockade_asks`,
   TEXTSTRA 0x7056).
2. **Evacuation Losses: matches the port.** With the three regiments'
   withdraw percent (`+0x60`) set to 3, all three were lost on the day they
   left: three "Evacuation Losses" rows (c-02) and "The following units were
   lost running an enemy blockade of Drall. / Wookiee Regiment" (c-03). With
   100 none was lost (b-04, b-05). The port rolls a regiment that leaves alone
   against its percent and files the same text (TEXTSTRA 0x70a8..0x70aa). The
   loss rate itself was set by hand and is not evidence.
3. **Production halt: matches the port.** Setting the blockade bits by hand
   makes the training Status read "Estimated Day of Completion: 0" and greys
   Build (f-03..f-05), but cycles already running finished on time (f-06,
   f-07): only the bit's transition puts a facility in state 4
   (`FUN_0053a7f0` -> slot `+0x1d4` -> `FUN_0053b2a0` -> `FUN_0053ab10`), and
   the edit skips it. The game would not begin a blockade over a moved fleet
   (part 21, six attempts). So the transition was made by the game itself
   through an uprising, which sets the same Suspended bit through the same
   function (`FUN_0050bbb0`, system `+0x88 & 0x24`): part 22, an unedited new
   Empire game, a Carrack queued at Balmorra (due day 108), two regiments
   scrapped below the garrison requirement. "Uprising Begins on Balmorra",
   the Status reads 0, and no "Shipyard Idle on Balmorra" came by day 128,
   when Balmorra changed hands; the same order without the uprising filed
   "Shipyard Idle on Balmorra" by day 110. A suspended yard's running cycle
   stops, as the port does (`production_cycle::suspended_systems`). The
   blockade itself was not the trigger in this capture; it reaches the same
   setter.
4. **Part 19 (no edit):** on the day "Coruscant Under Blockade" was filed, a
   character's Move from Coruscant showed no warning, but no Imperial fleet
   was visible there; the bit was most likely already clear. Not evidence
   against the warning.

## Captures

| File | SHA-256 |
|---|---|
| `2026-11-28-blockade-20/a-00-drallblk-loaded-sesswenna-d75.png` | `35ef6c6ec390876eb6545bef8e11b5f50b0871be5904423b01365477729667f4` |
| `2026-11-28-blockade-20/a-01-drall-imperial-fleet-icon-zoom-d75.png` | `6306376854daf6a468eb751be97dc1a79a7097d16b2e1ed74b79e5c28c60e29c` |
| `2026-11-28-blockade-20/a-02-drall-three-wookiee-regiments-d75.png` | `c0a4eae524f2b3502136224c1fc91edd946a372d1bbc480b8610664e43ad765d` |
| `2026-11-28-blockade-20/a-03-regiment-menu-d75.png` | `f42e8bc14b141cca6e810e1802d347ade16d8409386f7f089cf1169a81c2e92a` |
| `2026-11-28-blockade-20/b-01-move-evacuation-warning-d75.png` | `82f907728052504ae464f39cf77728a957623edf250b4a9b77047dbf1d38ed25` |
| `2026-11-28-blockade-20/b-02-evacuation-warning-scrolled-wookiee-20-days-d75.png` | `54f163c2419ecad545a413fd0f07f58442dd82cd46cf7368552c35ba323f4ba6` |
| `2026-11-28-blockade-20/b-03-confirmed-move-evacuation-warning-d75.png` | `91966b44fe4f2374a0f0a59408c0a07a10edc9fae085c8edb0d2502b3bacbb59` |
| `2026-11-28-blockade-20/b-04-wp100-troop-finder-svivren-3-no-losses-d77.png` | `25a11d0c980f6a73066b4789d81842b519c5ddf7b153f8e7b076e4b4a7851b4c` |
| `2026-11-28-blockade-20/b-05-wp100-index-empty-d77.png` | `619d62a60a126913d329ab248e2c8f6d7f4228a143fd00fdcb7da759adb30bf3` |
| `2026-11-28-blockade-20/c-00-drallwp3-loaded-d75.png` | `35ef6c6ec390876eb6545bef8e11b5f50b0871be5904423b01365477729667f4` |
| `2026-11-28-blockade-20/c-01-wp3-evacuation-warning-d75.png` | `d98a9f3559541bb89f4b5b8f4db4421604c0507dfb57b43518e147b87aa80e6c` |
| `2026-11-28-blockade-20/c-02-wp3-index-three-evacuation-losses-d75.png` | `5b67e5d19c74e5e2d5361ca34b47204c3d350ecdac7ac9ba6982080d5ad483b3` |
| `2026-11-28-blockade-20/c-03-msg-evacuation-losses-wookiee-drall-d75.png` | `fb9a74e33760eac2bd2e073b7151825bbc976766f1472fe12408260bfb417db8` |
| `2026-11-28-blockade-20/d-00-unedited-d71-training-band-menu-build-d75.png` | `36f986520e58e08bf96ede912d87b4de5c896cb84aa94cd5716937bf789e2287` |
| `2026-11-28-blockade-20/d-01-unedited-build-selection-na-alliance-negative-d75.png` | `8e8ff9f62cf0efceaaa2956fbcc2071fe3414a37ec166dae9a97c21d7b01b3e3` |
| `2026-11-28-blockade-20/e-00-dscor-control-moncal-training-eta303-d272.png` | `9355c0d43a54bf778066342ba007eec293f06a3b800513138d5f5f27b3dcd43f` |
| `2026-11-28-blockade-20/e-01-moncal-bit-only-edit-training-eta267-d243.png` | `9b8522c722d54dc31a07be15c5e0c60f1c2ee7678286f57d022f8abd0c0ca8e0` |
| `2026-11-28-blockade-20/e-02-moncal-index-d246.png` | `594d6a5d74d06a4843f8cb934bf37c5cfc5c0c60a15da5054937664a162c3c4b` |
| `2026-11-28-blockade-20/f-00-control-praesitlyn-training-eta262-d243.png` | `5084f7b4c44a86cefa27cf0962a0a074e399568c8468cf2829eb156b32718668` |
| `2026-11-28-blockade-20/f-01-control-praesitlyn-done-new-orders-d266.png` | `8d12a83f354d9aba3dedce4ed045f49cb33ed111faf3dc72fd8da0cd53e47d96` |
| `2026-11-28-blockade-20/f-02-praes-alliance-fleet-at-praesitlyn-d243.png` | `2e7fe4ce72fb9921889846b4e5e3e98ef587f2314ab3bc9c8c7abb4c824c3096` |
| `2026-11-28-blockade-20/f-03-praes-suspended-training-eta0-d243.png` | `625afa59377361331f6b682363e41b9a7334b3776cddf63e704b12498f29f15a` |
| `2026-11-28-blockade-20/f-04-praes-facility-band-menu-build-greyed-d243.png` | `b8f315c2e99a7231533b89ce1b94576a47fc9cd99f3d5254b8e7da4867adeadb` |
| `2026-11-28-blockade-20/f-05-praes-training-eta0-d246.png` | `e3d49244b3cde7b6255aec4a1a3e51105e28afea8e72138d5222b56bc6107e41` |
| `2026-11-28-blockade-20/f-06-praes-still-building-d259.png` | `e42f1e00067d8892b2bf5e2a7e0b9b802123a003ee6bfa5c97e2bf9e4abb61a4` |
| `2026-11-28-blockade-20/f-07-praes-both-done-no-new-orders-d268.png` | `1a5ee4e059020b5b8a9bfa7975b5ba3c35fbc8c8eb3c55d4b78c6ab057289e3d` |
| `2026-11-28-blockade-20/f-08-praes-index-d268.png` | `04cd22cc799eabbc00f4c2664b33e5a7ef3a39859d4dbd98aa82087f0108ce2c` |
| `2026-11-28-blockade-20/f-09-praes-alliance-fleet-still-there-d268.png` | `23c2433005872988890c31e5cd61fb550c386d32c86beab94bbf7ee6d9e7ade3` |
| `2026-11-28-blockade-20/z-00-guest-six-slots-identical-to-savebak1123.png` | `33e3e03e6ffeaf1067d40d683bd6ab0a23892ed134cd26ba20f336f87dc631b1` |
| `2026-11-29-blockade-21/a-00-praes2-training-eta262-d243.png` | `5084f7b4c44a86cefa27cf0962a0a074e399568c8468cf2829eb156b32718668` |
| `2026-11-29-blockade-21/a-01-praes2-fleet5-hyperdrive-no.png` | `6d7efe5a6156631332d9c5037913e5e2532c4917d16eb3d10cf7d8022a725169` |
| `2026-11-29-blockade-21/b-00-moncal2-training-eta267-d243.png` | `9b8522c722d54dc31a07be15c5e0c60f1c2ee7678286f57d022f8abd0c0ca8e0` |
| `2026-11-29-blockade-21/b-01-moncal2-squadron-confirmed-move-ignored.png` | `73db43d0589f063a1b3687f78bb0c0fe139ec13272d2688de061205802056076` |
| `2026-11-29-blockade-21/c-00-balm-carrack-queued.png` | `da0fba357239133bd9b2fb21367a80c3a3f1cbc0856c0bc1cd6142f090d44386` |
| `2026-11-29-blockade-21/c-01-balm-ship-eta108-d4.png` | `ba65162e0cfbc0fd4bb482739453688193c841ff1916a33e3547769f34c81f2e` |
| `2026-11-29-blockade-21/c-02-balm-imperial-fleets-gone-alliance-fleet2-in-orbit-d6.png` | `98598d7cac25b03db98d2245e69a145b957358cd463acd04481a83607d29244a` |
| `2026-11-29-blockade-21/c-03-balm-eta109-days7-9.png` | `3145a7477900c3c032317e3563c977b2632b7524f038c581a8b6534e2748d12c` |
| `2026-11-29-blockade-21/c-04-balm-alliance-icon-no-blockade-d9.png` | `fb275bc385d58e4a3edbfef629ad829495222b77ff79a23b07cd31bf3e8fef93` |
| `2026-11-29-blockade-21/d-00-balm3-ship-eta108-d4.png` | `ba65162e0cfbc0fd4bb482739453688193c841ff1916a33e3547769f34c81f2e` |
| `2026-11-29-blockade-21/d-01-balm3-both-imperial-fleets-sent.png` | `b9a39cde4a4a3da7e84d7d6ac6f55a54276751c4ed9003fbd60422bca6a67246` |
| `2026-11-29-blockade-21/d-02-balm3-eta109-d27.png` | `0fd90a2d4dfb33d02d158b8e3d7d6b0fd57366431ac6702711f9cfcb9afbbc44` |
| `2026-11-29-blockade-21/d-03-balm3-index-d110-216-no-blockade-shipyard-idle.png` | `53b2d690acace10a5892454a306c65445e1546406bebb0b48977f460aaceecfc` |
| `2026-11-29-blockade-21/z-00-guest-six-slots-identical.png` | `425684f32730208fe645ebce5882058d62b7c3413c1ffbd56644f2ff8d6367f4` |
| `2026-11-29-production-halt-22/a-00-stde-balmorra-carrack-eta108-d4.png` | `ba65162e0cfbc0fd4bb482739453688193c841ff1916a33e3547769f34c81f2e` |
| `2026-11-29-production-halt-22/a-01-coruscant-fleet1-scrapped-maintenance-374-d4.png` | `59cbf2b3abbbf9a961605ad8dc5971cea2886bb39cbbe0ddf977b01b9001a3d9` |
| `2026-11-29-production-halt-22/a-02-regiments-scrapped-uprising-begins-eta0-maint180-d4.png` | `a5fe2e44afba6954bcd2f80a92a4e9a3a31f1b9491b3b83d8836b97735193569` |
| `2026-11-29-production-halt-22/b-00-index-rounds-d93-257.png` | `a0f6af295532e93751f895ea0e5f8d241277430cbb2100d5a928bb52e047d54b` |
| `2026-11-29-production-halt-22/b-01-index-d97-128-no-shipyard-idle-uprising-ends-d128.png` | `94a4624df5c0f704ad7f6c9364545226bb1c4ea58ef5c3afda8cdf1cd49aa024` |
| `2026-11-29-production-halt-22/b-02-balmorra-alliance-shipyard-idle-no-carrack-d261-264.png` | `785a18c8b20786138fad92e98f321c624f49336e05dd8137947c3bd05b1cf6cb` |
| `2026-11-29-production-halt-22/c-00-control-balm3-shipyard-idle-on-balmorra-by-d110.png` | `53b2d690acace10a5892454a306c65445e1546406bebb0b48977f460aaceecfc` |
| `2026-11-29-production-halt-22/c-01-first-uprising-run-eta0-build-greyed-d6.png` | `3750760130fc9408e3d01aed2954145f92007beced06715bb0a5ee16a495b2f2` |
| `2026-11-29-production-halt-22/z-00-guest-six-slots-identical.png` | `56e6d6d4d4f64b89fc9dfd462642b682bf11b21a77136c91591c83e12651c50d` |
| `2026-11-29-blockade-21/e-00-corf-facility-eta44-d4.png` | `68b0b1d7d4bfb2fc3f0e45711f05695396dbf7d0022b0bb796c85cd4b8ed0029` |
| `2026-11-29-blockade-21/e-01-corf-orbit-only-alliance-fleet4-visible-d4.png` | `e0aa83c9d7882679ea619288a146a490bc01b589c1ae860a585e75563d2b45ad` |
| `2026-11-29-blockade-21/e-02-corf-eta45-days6-8.png` | `9adb4ec45137fd0a52716fc9414565a8b0e0bfa8047644a6cf1928bb9007ede3` |
| `2026-11-29-blockade-21/e-03-corf-index-only-fleet-arrives-d8.png` | `167ca242ad74b1515620df898780d3661f08e2cccd4166584add9e1c08397019` |
| `2026-11-29-blockade-21/z-01-guest-six-slots-identical-after-corf.png` | `a04b646691006657b1a3cbaa9a38956afb5b013a7d6683b786911c5343ca3687` |

# Native check of the player's orders

Date: 2026-11-28. These are agent checks, not human ones. Roadmap M1 and
the tracker item "Natywne sprawdzenie rozkazów gracza" ask that Move,
Confirmed Move, the troop load through the Fleet window and the mission
entry, which pass the browser gates for both sides, be checked in the
native Linux window.

## Setup

- Machine: CachyOS Linux, Hyprland (XWayland), NVIDIA driver.
- Driver: `cua-driver` 0.31.0, daemon in its standard permission mode,
  background X11 delivery only (the user's pointer never moved).
- Game: `target/release/open-rebellion`, SHA-256
  `66d6c8113cab3b3d4d576357c3b476e5184ddea717a8e45f1d663824e58e70bd`,
  built from `3f72dcec` (the dirty tree is the untracked web WASM only).
  Launched muted with `scripts/launch-native.sh`, seed 42, Alliance,
  "Easy, Small Galaxy, Standard Game". The window was 948 by 1026.
- Commands (`--commands`) reached a state only: `Start game: Alliance` and,
  in a discovery run, `Open fleet icon menu: <system>` for every system,
  which showed fleet icons at Corfai, Hoth, Praesitlyn and Yavin.
- The screenshots show original artwork, so they are not committed; their
  hashes are in `screenshots.sha256`.

## Move: passes

Driven with `cua-driver`:

1. A right click on Fleet 1 in the Yavin Fleet window opened its menu
   (Move, Confirmed Move, Planetary Bombardment, Planetary Assault, Rename,
   Encyclopedia, Status, Scrap) (`discover2/yavin-menu.png`).
2. Move turned the pointer into the targeting cross (`discover2/move-4.png`).
3. A press on Gamorr in the Dufilvan sector window, a short pointer move
   and the release gave the order. Fleet 1 left the Yavin window on day 22
   (`discover2/t-3.png`), and the Fleet Finder's Display opened the Gamorr
   window for it (`discover2/t-9.png`).
4. On day 103 the fleet icon stood at Gamorr and the system showed its
   values (`discover2/move-arrived-day103.png`).

While the fleet travelled, Gamorr was unexplored for the Alliance, so the
Gamorr window listed nothing (`visible_fleets` gates on `side_explored`);
on arrival the copy went live and explored. Whether the original lists an
own fleet in hyperspace at an unexplored destination was not checked.

## The first try: cua-driver could not place a target

The background input cannot place a target reliably. The game reads the
targeting release from egui's latest pointer position (`main.rs`
`targeting_held && is_mouse_button_released`, `pointer.latest_pos()`), and
`cua-driver`'s background clicks and presses do not move that pointer
reliably:

- a plain `click` on a menu item first only hovers it, a second click
  chooses it;
- the target pick needs `mouse_button_down`, `mouse_drag` and
  `mouse_button_up`, and even then the release was read at an earlier
  position. A temporary trace (not committed) logged a Move released on
  Selonia as
  `destination=SystemKey(100v1) join=Some(FleetKey(2v1)) checked=Err("a fleet cannot move into itself")`:
  the point of the earlier right click on Fleet 1's own entry
  (`alliance-confirmed/a-13.png`).
- Four Confirmed Move attempts chose their target frame (Toprawa, Ord
  Mantell, Kashyyyk, Selonia) but issued no order.

A real mouse sends motion before every press, so this is a limit of the
harness, not a finding against the game. `cua-driver`'s `drag` tool
(a uinput pointer) was not used on the user's desktop, and
`move_cursor` only moves the driver's own cursor overlay: a hover over a
menu item with it left the item unlit (tested). The second run below used a nested X server with `xdotool`.

## Second run: Xvfb and xdotool, all four pass

Later on 2026-11-28 the owner installed `xorg-server-xvfb`,
`xorg-server-xephyr` and `xdotool`. The same binary
(`66d6c811...`, now from `b5a5f023`; the commits since `3f72dcec` are
documentation only) ran on `Xvfb :99` (1280 by 1024, Mesa software GL),
seed 42, Alliance, started with `Start game: Alliance` and
`Open Fleet window: Yavin`. `xdotool` sent real pointer motion before every
press. Screenshots are under
`.artifacts/native-checks/2026-11-28-player-orders/xvfb/` (hashes in
`xvfb-screenshots.sha256`; original artwork, not committed).

1. **Confirmed Move passes.** A right click on Fleet 1 opened its menu
   (`07`), and Confirmed Move turned the pointer into the targeting cross.
   A release over the galaxy map's Corellian sector picked nothing, as a
   sector is not a system. With the Corellian sector window open, the
   cross framed Selonia (`15`). The release opened the confirmation window
   "Transit time in days / Fleet 1: 92" (`16`). The check mark sent the
   fleet: Fleet 1 left the Yavin window and a fleet icon stood at Selonia
   (`17`).
2. **A troop load refused for want of room.** Corfai's Fleet 4 is one
   Corellian Corvette. An Alliance Army Regiment's Move released on it was
   refused (the advisor's refusal reaction; `26`). CAPSHPSD gives the
   Corellian Corvette (id 69, TEXTSTRA 10053) `troop_capacity` 0, so the
   refusal is right.
3. **The unload and the troop load pass.** The Fleet Finder (F3, Display)
   opened Hoth's Fleet 2: a Medium Transport (capacity 2) and a Corellian
   Corvette, with two Alliance Fleet Regiments aboard (2/2, `37`).
   - A drag from the Troops tab onto Hoth's Defenses window put one
     regiment on the planet: the fleet shows 1/2 and the Trooper Regiments
     page lists five (`40`).
   - An Alliance Army Regiment's pop-up Move released on Fleet 2's entry
     in the Fleet window boarded it: the Troops tab lists it, the fleet
     shows 2/2 and the planet four (`43`). No refusal was logged.
   - An aboard regiment's pop-up menu greys Move and Confirmed Move
     (`38`); the unload goes by drag, as `ghidra/notes/regiment-unload.md`
     and the browser gate's `unload` case have it.
4. **The mission entry passes.** Mon Mothma's Mission, released on Hoth's
   Defenses window, opened Create Mission with Recruitment and the target
   Hoth (`48`). The check mark started it: she left the Personnel page
   (`49`) and the Rebel mission icon appeared at Hoth in the Churba sector
   window (`51`). An earlier Mission for the Bothan Spies released on
   Lelmra, an unexplored neutral system, opened no dialog. The original
   opens none when the team has no kind for the target (`FUN_0042a320`).
   That release was not traced further.
5. **Quitting is clean on Mesa.** Escape to the main menu and Escape again
   logged `[quit] audio_stopped=true cleanup=complete` and the process
   ended with no abort, unlike the NVIDIA runs below.

## Third run: the Empire side, all four pass

Same binary and harness, seed 42, `Start game: Empire` only. Screenshots
under `.artifacts/native-checks/2026-11-28-player-orders/xvfb-empire/`
(hashes in `xvfb-empire-screenshots.sha256`).

1. **The troop load and unload pass.** The Fleet Finder's Imperial filter
   and Display opened Coruscant's Fleet 1 (an Imperial Star Destroyer and
   escorts) with three Stormtrooper Regiments aboard, 3/3 (`08`).
   - A planet regiment's Move released on the full fleet was refused (one
     advisor refusal logged; nothing moved, `13`).
   - A drag from the Troops tab onto Coruscant's Defenses window landed one
     regiment: 2/3, seven on the planet (`14`).
   - A planet regiment's Move onto Fleet 1 boarded it: 3/3, six on the
     planet, no refusal (`15`).
2. **The mission entry passes.** Darth Vader's Mission released on
   Coruscant's Defenses window opened Create Mission (Recruitment,
   Coruscant, `17`). The check mark started it: Vader left the Personnel
   page (`18`) and the Imperial mission icon stood at Coruscant (`19`).
3. **Confirmed Move passes.** Fleet 1's Confirmed Move released on
   Chandrila in the Sesswenna sector window opened "Transit time in days /
   Fleet 1: 6" over the Imperial picture (`21`). The check mark sent it on
   day 10 (`22`); by day 18 Fleet 1 stood in Chandrila's Fleet window
   (`29`).
4. **Move passes.** Fleet 2's Move from the Bortras Fleet window, released
   on Balmorra, sent it at once: Bortras lost its fleet icon and one stood
   at Balmorra (`26`).
5. Quitting through the main menu was clean again.

## Finding: abort at exit on NVIDIA

Quitting through the main menu (Escape from the galaxy, then Escape) ends
with `*** buffer overflow detected ***: terminated` after
`[quit] audio_stopped=true cleanup=complete`, every time (2 of 2). The core
dump's stack:

```
__chk_fail <- libxcb.so.1 xcb_get_extension_data <- xcb_send_request
<- xcb_dri3_free_syncobj <- libnvidia-egl-xlib.so.1 <- libEGL_nvidia.so.0
<- __cxa_finalize
```

NVIDIA's EGL library frees its DRI3 sync objects in its exit destructor
and sends an X request on a connection that is already closed. The game
has finished its own cleanup by then (saves are written), but the process
dies with SIGABRT and a core dump. The process held 97 descriptors, so it
is not the `FD_SET` limit. A fix (end EGL before the X display closes, or
leave with `_exit` after cleanup) is a platform choice left to the owner.

Fixed 2026-12-01: the Linux build leaves with `_exit` after the quit's
cleanup (`../2026-12-01-nvidia-exit/README.md`; 2 of 2 aborts before,
3 of 3 clean exits after).

## Conclusion

All four orders pass in the native Linux window on both sides: on the
Alliance side Move with `cua-driver` and the other three with `Xvfb` and
`xdotool`; on the Empire side all four with `Xvfb` and `xdotool`. The NVIDIA
exit abort stayed open as a platform finding (it does not occur on Mesa);
it is fixed on 2026-12-01 (`../2026-12-01-nvidia-exit/`).

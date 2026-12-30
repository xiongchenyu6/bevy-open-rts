# The game in a browser

The page is a small program of its own (`web/`) around the game, which is one engine file and many asset files. It
can be installed, and it keeps what has been downloaded for playing without a network.

## What is loaded when

- **Start** loads the engine and what the menus need. A battle needs much more: models, ground, sounds. That is
  fetched when the first battle begins, after the page has said how much it is. Going back at this point starts
  nothing, and what has arrived is kept.
- `MENU_FILES` in `src/web_delivery.rs` lists what the menus may read. `tools/generate_web_manifest.py` and
  `web/sw.js` sort files by the same list. The game waits with everything else until the page says that the battle
  files are there.
- Eight files are fetched at a time, two of them the largest that are missing: most files are small and mostly
  waited for. A file that breaks off, or brings nothing for twenty seconds, is fetched again up to three times.
- Every file is known by its hash and never changes under its address. An update therefore loads only what is new,
  and only after the player has agreed. A running match is never reloaded.
- **Downloads** on the page shows what is kept, loads everything at once, or removes it.
- The build puts a list of permitted files into `target/web-dist/`, nothing else. The two releases before the
  current one stay available for pages that are still open.

## Fingers

Screens whose short side is below 520 pixels get the layout for fingers (`Screen` in `src/ui.rs`): larger buttons,
the map at the top. The controls are in the [player guide](PLAYER_GUIDE.md). A phone held upright is asked to turn.

## Tests

```sh
npm ci --prefix scripts/browser-smoke
export NODE_PATH="$PWD/scripts/browser-smoke/node_modules"
python3 -m unittest discover -s tools -p 'test_*.py'    # list of files, releases, reuse of the engine
node tools/test_pwa_cache.cjs                           # the keeper of the files
node tools/test_pwa_demand.cjs                          # what is fetched when, and playing offline
node tools/test_pwa_update_ui.cjs                       # the page before the game, and updates
node tools/test_start_page.cjs                          # no graphics card, and a phone held upright
node tools/test_room_page.cjs                           # the page of somebody who is in a room with others
node tools/test_download_retry.cjs                      # broken downloads
npm --prefix scripts/browser-smoke run smoke            # a battle at a desk
npm --prefix scripts/browser-smoke run offline          # a battle on a phone's screen, then without a connection
npm --prefix scripts/browser-smoke run multiplayer      # two browsers in one match
```

The first seven put a stand-in in the place of the engine. The last three play the real game: they need
`target/web-dist` on `OPEN_BEVY_GAME_URL` (default `http://127.0.0.1:8080/`) and a browser with WebGPU. They find the
controls by their places, which are written in `scripts/browser-smoke/game.mjs`.
Real phones have not been tested.

# Upgrade plan

One rule for all stages: what is drawn is what the rules do. Every stage ends with a green test run and pictures of real play.

## Stage 1: Battlefields
**Goal**: eight maps from one description each; height, cliffs, ramps, water, rocks, woods and tracks drive navigation, building, minimap, fog and picture.
**Success Criteria**: every start, resource, neutral building, crate and mission wave stands on open connected ground; no path crosses ground drawn as blocked; four biomes that look like places.
**Tests**: `terrain::tests`, `terrain::scatter::tests`, `maps::tests`, `campaign::tests::every_wave_arrives_on_open_ground_and_can_march_to_its_target`.
**Status**: Complete

## Stage 2: Armies with a face
**Goal**: three factions with their own units and buildings, readable at playing zoom; moving parts, construction, damage and wreck states; short rosters with real differences.
**Success Criteria**: no two factions share a model; every unit can be told apart in a grey silhouette sheet; 200 units on screen hold 60 frames per second on the test machine.
**Tests**: every registry entry has a model, an icon, a price, a counter; part and muzzle data match the meshes.
**Status**: Complete but for the frame rate, which is still to be measured

## Stage 3: Combat and movement that read
**Goal**: projectiles carry the damage, impacts, explosions, wrecks and scorch marks; bodies never overlap; groups keep formation.
**Success Criteria**: damage lands with the picture; no two ground bodies overlap for longer than half a second; no unit enters a building or blocked ground in simulated matches.
**Tests**: movement and combat invariants over whole headless matches; online snapshot tests.
**Status**: Complete (what the review found is in stage 6)

## Stage 4: Interface and sound
**Goal**: one style for battle, menus, briefing and results on desktop and phone; icons and tooltips; a full sound set and music.
**Success Criteria**: the field is free, every control has a tooltip, every action has a sound and a visible answer.
**Tests**: layout tests at 1920x1080, 1280x720 and 844x390; loudness report of all sounds.
**Status**: Complete (what the review found is in stage 6)

## Stage 5: Balance and review
**Goal**: matches of 8 to 15 minutes, equal chances for the factions, a campaign that can be won; a review by a fresh critic.
**Success Criteria**: faction win rates between 40 and 60 percent in the headless sweep.
**Tests**: duel sweep, campaign play-through, web build.
**Status**: Complete (Alliance, Demon and Chaos won 12 of 24 each)

## Stage 6: Second pass
**Goal**: every point of the review is fixed or named in the report. First what decides whether this is a game: one clear end, bodies that keep apart, guns that need a clear line, living tanks that do not look like wrecks, blasts that do not hide the fight, a fair first attack on Easy, computer players that attack in groups and defend, an arc of tanks around a target. Then the smaller points.
**Success Criteria**: a test or a film for each of the first eight; the duel sweep as in stage 5 after the changes.
**Tests**: `rules`, `ai::tests`, `combat::tests`, `movement::tests`; films of battles; both sweeps; a played victory and defeat; the web build.
**Status**: In Progress (rules and pictures are written; films, sweeps, mission pictures, documents to do)
